//! Sync plumbing shared by every way computers connect (shared folder, sync
//! server). It only moves Yjs updates and manifests around; merging is done
//! by Yjs, so two people editing offline never produce a conflicting copy.
//!
//! Local edits are collected in an outbox while a sync is on. A transport
//! drains the outbox, sends the updates on, and hands updates from other
//! computers to [`Workspace::apply_remote`], which saves them and refreshes
//! the index.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use uuid::Uuid;
use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{Doc, Origin, ReadTxn, StateVector, Transact, Update};

use crate::catalog::Catalog;
use crate::error::{Error, Result};
use crate::project::{DocumentKind, Manifest};
use crate::stripboard::Stripboard;
use crate::workspace::Workspace;

/// Transaction origin for changes that came from another computer, so they
/// are not sent back out.
pub const REMOTE: &str = "remote";
const OBSERVER: &str = "prepro-outbox";

/// Updates for one document each, oldest first.
type Queue = Arc<Mutex<Vec<(Uuid, Vec<u8>)>>>;

/// Updates made on this computer that other computers have not seen yet.
#[derive(Default, Clone)]
pub(crate) struct Outbox {
    on: Arc<AtomicBool>,
    queue: Queue,
    /// Top-level parts of each document changed on this computer since its
    /// last save, so access can be checked per kind of paperwork.
    touched: Arc<Mutex<HashMap<Uuid, BTreeSet<String>>>>,
}

/// The names of the top-level parts a transaction changed.
pub(crate) fn roots_changed(txn: &yrs::TransactionMut) -> BTreeSet<String> {
    txn.changed_parent_types()
        .iter()
        .filter_map(|b| match b.id() {
            yrs::branch::BranchID::Root(name) => Some(name.to_string()),
            yrs::branch::BranchID::Nested(_) => None,
        })
        .collect()
}

/// Which top-level parts of `doc` an update would change, without
/// changing `doc`: the server checks these against someone's access.
pub fn roots_touched(doc: &Doc, update: &[u8]) -> Option<BTreeSet<String>> {
    use yrs::updates::decoder::Decode;
    let scratch = crate::script::new_doc();
    {
        let full = doc
            .transact()
            .encode_state_as_update_v1(&StateVector::default());
        let mut txn = scratch.transact_mut();
        txn.apply_update(yrs::Update::decode_v1(&full).ok()?).ok()?;
    }
    // Roots a copy only knows from an update have no type yet, and changes
    // to an untyped root aren't reported: give each the type it has here.
    {
        let txn = doc.transact();
        let roots: Vec<(String, yrs::Out)> =
            txn.root_refs().map(|(n, o)| (n.to_owned(), o)).collect();
        drop(txn);
        for (name, out) in roots {
            match out {
                yrs::Out::YMap(_) => {
                    scratch.get_or_insert_map(name.as_str());
                }
                yrs::Out::YArray(_) => {
                    scratch.get_or_insert_array(name.as_str());
                }
                yrs::Out::YText(_) => {
                    scratch.get_or_insert_text(name.as_str());
                }
                yrs::Out::YXmlFragment(_) => {
                    scratch.get_or_insert_xml_fragment(name.as_str());
                }
                // Never used here yet: any type will do to hear about changes.
                _ => {
                    scratch.get_or_insert_map(name.as_str());
                }
            }
        }
    }
    let names = |d: &Doc| -> BTreeSet<String> {
        d.transact()
            .root_refs()
            .map(|(n, _)| n.to_owned())
            .collect()
    };
    let before = names(&scratch);
    let seen = Arc::new(Mutex::new(BTreeSet::new()));
    let s = seen.clone();
    scratch
        .observe_after_transaction("prepro-roots", move |txn| {
            if let Ok(mut set) = s.lock() {
                set.extend(roots_changed(txn));
            }
        })
        .ok()?;
    scratch
        .transact_mut()
        .apply_update(yrs::Update::decode_v1(update).ok()?)
        .ok()?;
    let mut out = seen.lock().ok()?.clone();
    // A root the update brings in for the first time counts as changed.
    out.extend(names(&scratch).difference(&before).cloned());
    Some(out)
}

impl Outbox {
    fn push(&self, id: Uuid, update: Vec<u8>) {
        if let Ok(mut q) = self.queue.lock() {
            q.push((id, update));
        }
    }

    /// Starts listening to a document's local changes.
    pub(crate) fn watch(&self, id: Uuid, doc: &Doc) {
        let me = self.clone();
        let remote = Origin::from(REMOTE);
        // Only fails if a transaction is open, which never happens here.
        let _ = doc.observe_update_v1(OBSERVER, move |txn, e| {
            if me.on.load(Ordering::SeqCst) && txn.origin() != Some(&remote) {
                me.push(id, e.update.clone());
            }
        });
        let touched = self.touched.clone();
        let remote = Origin::from(REMOTE);
        let _ = doc.observe_after_transaction(OBSERVER, move |txn| {
            if txn.origin() != Some(&remote) {
                let roots = roots_changed(txn);
                if !roots.is_empty()
                    && let Ok(mut t) = touched.lock()
                {
                    t.entry(id).or_default().extend(roots);
                }
            }
        });
    }

    /// Whether a document changed here since last asked.
    pub(crate) fn has_touched(&self, id: Uuid) -> bool {
        self.touched
            .lock()
            .map(|t| t.get(&id).is_some_and(|r| !r.is_empty()))
            .unwrap_or(false)
    }

    /// The top-level parts of a document changed here since last asked.
    pub(crate) fn take_touched(&self, id: Uuid) -> BTreeSet<String> {
        self.touched
            .lock()
            .ok()
            .and_then(|mut t| t.remove(&id))
            .unwrap_or_default()
    }

    /// Drops queued changes to a document that were undone.
    pub(crate) fn forget(&self, id: Uuid) {
        if let Ok(mut q) = self.queue.lock() {
            q.retain(|(d, _)| *d != id);
        }
    }

    /// Queues a document's whole state, for a document that just appeared.
    pub(crate) fn announce(&self, id: Uuid, doc: &Doc) {
        if self.on.load(Ordering::SeqCst) {
            let full = doc
                .transact()
                .encode_state_as_update_v1(&StateVector::default());
            self.push(id, full);
        }
    }
}

/// What applying a batch of remote changes did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Applied {
    /// Documents whose content changed.
    pub changed: Vec<Uuid>,
    /// The manifest changed (new documents, title or palette).
    pub manifest: bool,
}

impl Applied {
    pub fn any(&self) -> bool {
        self.manifest || !self.changed.is_empty()
    }
}

impl Workspace {
    /// Turns collecting of local changes on or off. Off while no sync is set
    /// up, so the outbox doesn't grow forever.
    pub fn set_sync_enabled(&mut self, on: bool) {
        self.outbox.on.store(on, Ordering::SeqCst);
        if !on && let Ok(mut q) = self.outbox.queue.lock() {
            q.clear();
        }
    }

    /// Every synced document: the catalog, the stripboard and the scripts.
    pub fn synced_docs(&self) -> Vec<Uuid> {
        let mut ids = vec![self.project.catalog_id()];
        if let Some((id, _)) = &self.stripboard {
            ids.push(*id);
        }
        if let Some((id, _)) = &self.comments {
            ids.push(*id);
        }
        ids.extend(self.script_ids());
        ids
    }

    /// Which top-level parts of a document an update would change (`None`
    /// for a document this side doesn't have or a damaged update).
    pub fn roots_touched(&self, id: Uuid, update: &[u8]) -> Option<BTreeSet<String>> {
        roots_touched(self.doc_by_id(id)?, update)
    }

    pub(crate) fn doc_by_id(&self, id: Uuid) -> Option<&Doc> {
        if id == self.project.catalog_id() {
            return Some(self.catalog.doc());
        }
        if let Some((sid, b)) = &self.stripboard
            && *sid == id
        {
            return Some(b.doc());
        }
        if let Some((cid, doc)) = &self.comments
            && *cid == id
        {
            return Some(doc);
        }
        self.scripts.get(&id)
    }

    /// The whole of one document, as a single update.
    pub fn full_state(&self, id: Uuid) -> Result<Vec<u8>> {
        let doc = self
            .doc_by_id(id)
            .ok_or_else(|| Error::UnknownDocument(id.to_string()))?;
        Ok(doc
            .transact()
            .encode_state_as_update_v1(&StateVector::default()))
    }

    /// What this computer has of a document, as an encoded state vector.
    pub fn state_vector(&self, id: Uuid) -> Result<Vec<u8>> {
        let doc = self
            .doc_by_id(id)
            .ok_or_else(|| Error::UnknownDocument(id.to_string()))?;
        Ok(doc.transact().state_vector().encode_v1())
    }

    /// The part of a document that a computer with state vector `sv` lacks.
    pub fn diff_since(&self, id: Uuid, sv: &[u8]) -> Result<Vec<u8>> {
        let doc = self
            .doc_by_id(id)
            .ok_or_else(|| Error::UnknownDocument(id.to_string()))?;
        let sv = StateVector::decode_v1(sv)
            .map_err(|_| Error::Invalid("received a damaged state vector".into()))?;
        Ok(doc.transact().encode_state_as_update_v1(&sv))
    }

    /// Local changes not yet sent, merged into one update per document.
    pub fn take_outgoing(&mut self) -> Vec<(Uuid, Vec<u8>)> {
        let drained = match self.outbox.queue.lock() {
            Ok(mut q) => std::mem::take(&mut *q),
            Err(_) => return Vec::new(),
        };
        let mut by_doc: BTreeMap<Uuid, Vec<Vec<u8>>> = BTreeMap::new();
        for (id, u) in drained {
            by_doc.entry(id).or_default().push(u);
        }
        by_doc
            .into_iter()
            .filter_map(|(id, ups)| {
                if ups.len() == 1 {
                    return ups.into_iter().next().map(|u| (id, u));
                }
                let refs: Vec<&[u8]> = ups.iter().map(|u| u.as_slice()).collect();
                yrs::merge_updates_v1(refs).ok().map(|u| (id, u))
            })
            .collect()
    }

    /// Merges another computer's manifest and loads any documents it added.
    pub fn merge_manifest(&mut self, other: &Manifest) -> Result<bool> {
        let before_title = self.project.manifest().title.clone();
        let before_palette = self.project.manifest().palette.clone();
        let before_pro = self.project.manifest().pro.clone();
        let removed_before = self.project.manifest().removed.len();
        let added = self.project.merge_manifest(other)?;
        // Scripts someone else deleted leave this computer too.
        let gone = self.project.manifest().removed.len() != removed_before;
        if gone {
            let keep = self.script_ids();
            self.scripts.retain(|id, _| keep.contains(id));
            self.reindex_pub()?;
        }
        for meta in &added {
            match meta.kind {
                DocumentKind::Script => {
                    let doc = self.project.load_doc(meta.id)?;
                    self.outbox.watch(meta.id, &doc);
                    self.scripts.insert(meta.id, doc);
                }
                DocumentKind::Stripboard => self.adopt_canonical_stripboard()?,
                DocumentKind::Comments => self.adopt_comments()?,
                _ => {}
            }
        }
        let changed = !added.is_empty()
            || gone
            || before_title != self.project.manifest().title
            || before_palette != self.project.manifest().palette
            || before_pro != self.project.manifest().pro;
        Ok(changed)
    }

    /// Picks the stripboard to show when more than one exists (two computers
    /// started schedules offline in an older version): the earliest one.
    pub(crate) fn adopt_canonical_stripboard(&mut self) -> Result<()> {
        let best = self
            .project
            .manifest()
            .documents
            .iter()
            .filter(|d| d.kind == DocumentKind::Stripboard)
            .min_by_key(|d| (d.created_at, d.id))
            .map(|d| d.id);
        let Some(id) = best else { return Ok(()) };
        if self.stripboard.as_ref().map(|(s, _)| *s) == Some(id) {
            return Ok(());
        }
        let doc = self.project.load_doc(id)?;
        self.outbox.watch(id, &doc);
        self.stripboard = Some((id, Stripboard::new(doc)));
        Ok(())
    }

    /// Loads the comments document, if the project has one (the earliest,
    /// should two ever exist).
    pub(crate) fn adopt_comments(&mut self) -> Result<()> {
        let best = self
            .project
            .manifest()
            .documents
            .iter()
            .filter(|d| d.kind == DocumentKind::Comments)
            .min_by_key(|d| (d.created_at, d.id))
            .map(|d| d.id);
        let Some(id) = best else { return Ok(()) };
        if self.comments.as_ref().map(|(c, _)| *c) == Some(id) {
            return Ok(());
        }
        let doc = self.project.load_doc(id)?;
        self.outbox.watch(id, &doc);
        self.comments = Some((id, doc));
        Ok(())
    }

    /// Applies changes from other computers, saves what changed and refreshes
    /// the index once. Updates for documents this computer doesn't know are
    /// skipped; they arrive again after the manifest that names them.
    pub fn apply_remote(&mut self, updates: &[(Uuid, Vec<u8>)]) -> Result<Applied> {
        let mut changed: Vec<Uuid> = Vec::new();
        for (id, bytes) in updates {
            let Some(doc) = self.doc_by_id(*id) else {
                continue;
            };
            let Ok(update) = Update::decode_v1(bytes) else {
                continue;
            };
            let before = doc.transact().snapshot();
            {
                let mut txn = doc.transact_mut_with(REMOTE);
                if txn.apply_update(update).is_err() {
                    continue;
                }
            }
            let after = doc.transact().snapshot();
            if before != after && !changed.contains(id) {
                changed.push(*id);
            }
        }
        for id in &changed {
            if let Some(doc) = self.doc_by_id(*id) {
                self.project.save_doc(*id, doc)?;
            }
        }
        if !changed.is_empty() {
            if changed.contains(&self.project.catalog_id()) {
                // The catalog object caches nothing, but rebuild it so any
                // future caching stays correct.
                let doc = self.catalog.doc().clone();
                self.catalog = Catalog::new(doc);
            }
            self.reindex_pub()?;
        }
        Ok(Applied {
            changed,
            manifest: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::CrewPatch;

    fn pair() -> (tempfile::TempDir, Workspace, Workspace) {
        let dir = tempfile::tempdir().unwrap();
        let mut a = Workspace::create(dir.path().join("a"), "Short").unwrap();
        let b =
            Workspace::create_from_manifest(dir.path().join("b"), a.project().manifest()).unwrap();
        let mut b = b;
        a.set_sync_enabled(true);
        b.set_sync_enabled(true);
        (dir, a, b)
    }

    fn exchange(from: &mut Workspace, to: &mut Workspace) -> Applied {
        to.merge_manifest(&from.project().manifest().clone())
            .unwrap();
        let out = from.take_outgoing();
        to.apply_remote(&out).unwrap()
    }

    #[test]
    fn a_deleted_script_stays_deleted_everywhere() {
        let (_d, mut a, mut b) = pair();
        let made = a
            .import_script("INT. KITCHEN - NIGHT\n\nMara waits.\n", "Night")
            .unwrap();
        let id = made.document.id;
        exchange(&mut a, &mut b);
        assert!(b.script_ids().contains(&id));
        // B still has the old manifest that lists the script.
        let old = b.project().manifest().clone();
        a.remove_script(id).unwrap();
        assert!(!a.script_ids().contains(&id));
        assert!(a.summary().is_ok());
        let _ = a.board();
        a.merge_manifest(&old).unwrap();
        assert!(
            !a.script_ids().contains(&id),
            "an older manifest doesn't bring it back"
        );
        assert!(b.merge_manifest(&a.project().manifest().clone()).unwrap());
        assert!(!b.script_ids().contains(&id));
        assert!(b.scenes(id).is_err());
        assert!(a.remove_script(id).is_err());
    }

    #[test]
    fn edits_on_two_computers_merge() {
        let (_d, mut a, mut b) = pair();
        a.add_element("props", "Revolver", "").unwrap();
        b.add_element("props", "Pocket watch", "").unwrap();
        b.add_shoot_day("2027-01-04").unwrap();
        let got = exchange(&mut a, &mut b);
        assert_eq!(got.changed, vec![a.project().catalog_id()]);
        exchange(&mut b, &mut a);
        let names = |w: &Workspace| {
            let mut n: Vec<String> = w.elements().into_iter().map(|e| e.name).collect();
            n.sort();
            n
        };
        assert_eq!(names(&a), vec!["Pocket watch", "Revolver"]);
        b.add_comment(&crate::NewComment::on("general:x", "Ana", "Rain plan?"))
            .unwrap();
        a.add_comment(&crate::NewComment::on("general:x", "Jo", "Tent."))
            .unwrap();
        exchange(&mut b, &mut a);
        exchange(&mut a, &mut b);
        assert_eq!(a.comments(None).len(), 2);
        assert_eq!(b.comments(None).len(), 2);
        assert_eq!(names(&a), names(&b));
        assert_eq!(a.board().days.len(), 1);
        // Nothing echoes back: a's outbox holds no remote changes.
        assert!(a.take_outgoing().is_empty());
        // And it survives reopening.
        let root = a.project().root().to_path_buf();
        drop(a);
        let a = Workspace::open(&root).unwrap();
        assert_eq!(names(&a), names(&b));
        assert_eq!(a.board().days.len(), 1);
    }

    #[test]
    fn both_computers_starting_a_schedule_share_one_stripboard() {
        let (_d, mut a, mut b) = pair();
        a.add_shoot_day("2027-01-04").unwrap();
        b.add_shoot_day("2027-01-05").unwrap();
        exchange(&mut a, &mut b);
        exchange(&mut b, &mut a);
        assert_eq!(a.board().days.len(), 2);
        assert_eq!(b.board().days.len(), 2);
        let boards = a
            .project()
            .manifest()
            .documents
            .iter()
            .filter(|d| d.kind == DocumentKind::Stripboard)
            .count();
        assert_eq!(boards, 1);
    }

    #[test]
    fn new_scripts_and_records_travel() {
        let (_d, mut a, mut b) = pair();
        let r = a
            .import_script("INT. KITCHEN - NIGHT\n\nMara loads a REVOLVER.\n", "Draft")
            .unwrap();
        a.add_crew(&CrewPatch {
            name: Some("Ana Ruiz".into()),
            role: Some("Gaffer".into()),
            ..Default::default()
        })
        .unwrap();
        let got = exchange(&mut a, &mut b);
        assert!(got.changed.contains(&r.document.id));
        assert_eq!(b.scenes(r.document.id).unwrap().len(), 1);
        assert_eq!(b.crew()[0].name, "Ana Ruiz");
    }

    #[test]
    fn diffs_by_state_vector() {
        let (_d, mut a, mut b) = pair();
        a.add_element("props", "Revolver", "").unwrap();
        let id = a.project().catalog_id();
        let sv = b.state_vector(id).unwrap();
        let diff = a.diff_since(id, &sv).unwrap();
        b.apply_remote(&[(id, diff)]).unwrap();
        assert_eq!(b.elements().len(), 1);
        // Applying the same thing twice changes nothing.
        let again = b.apply_remote(&[(id, a.full_state(id).unwrap())]).unwrap();
        assert!(again.changed.is_empty());
    }

    #[test]
    fn nothing_is_collected_while_sync_is_off() {
        let (_d, mut a, _b) = pair();
        a.set_sync_enabled(false);
        a.add_element("props", "Revolver", "").unwrap();
        assert!(a.take_outgoing().is_empty());
    }
}
