//! Ctrl+Z for every list page, table, and the stripboard. It watches the
//! production's documents (the catalog of lists, the stripboard, and the
//! scripts) and keeps every change made on this computer, one step per
//! command, so a step that touched several documents (renaming a tag in
//! the lists and in the script) comes back as one.
//!
//! Changes from other computers are never undone here: they arrive with the
//! sync's own origin, which the undo history doesn't record. Pages that keep
//! their own undo (the script editor, drawing, 3D blocking) pause it, so
//! their changes stay theirs. The history lives in memory until the
//! production is closed.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use uuid::Uuid;
use yrs::undo::Options;
use yrs::{Doc, Out, ReadTxn, Transact, UndoManager};

use crate::error::Result;
use crate::project::DocumentKind;
use crate::workspace::Workspace;

/// Top-level parts that aren't changes someone would want to step back
/// through: bookkeeping, comments, pictures, and saved versions.
const SKIP: &[&str] = &[
    "opened",
    "published",
    "versions",
    "comments",
    "avatars",
    "images",
    "pages",
    "revisions",
    "episode",
    "review_stats",
];

/// Parts of the catalog that are created on first use: made ahead of time,
/// so the very first change to each can be undone too.
const CATALOG_PARTS: &[&str] = &[
    "elements",
    "crew",
    "cast",
    "locations",
    "equipment",
    "equipment_dismissed",
    "shots",
    "shot_order",
    "production",
    "synopses",
    "estimates",
    "rules",
    "clashes_ok",
    "dood",
    "reports",
    "exhibit_g",
    "overheads",
    "frames",
    "calls",
    "schedule",
];

pub(crate) struct AppUndo {
    mgr: UndoManager,
    /// Each document being watched, with the parts already in scope.
    docs: Vec<(Uuid, DocumentKind, Doc, Vec<String>)>,
    /// Steps that can be undone or redone, as how many history entries each
    /// one made (one per document it touched).
    undo: Vec<usize>,
    redo: Vec<usize>,
    /// The undo history's length when the current command began.
    before: usize,
    paused: Arc<AtomicBool>,
}

// SAFETY: the undo history is reached only through `&mut Workspace`, which
// the app and the sync server keep behind a mutex, and the documents it
// watches are changed only through that same workspace. So it is never used
// from two threads at once; it only has to be able to move between them.
unsafe impl Send for AppUndo {}

impl AppUndo {
    fn new(paused: Arc<AtomicBool>) -> Self {
        let flag = paused.clone();
        let options = Options {
            capture_timeout_millis: 0,
            capture_transaction: Some(Arc::new(move |_| !flag.load(Ordering::SeqCst))),
            ..Options::default()
        };
        AppUndo {
            mgr: UndoManager::with_options(options),
            docs: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            before: 0,
            paused,
        }
    }

    /// Brings every part of `doc` into scope that isn't already.
    fn watch(&mut self, id: Uuid, kind: DocumentKind, doc: &Doc) {
        if kind == DocumentKind::Catalog {
            for name in CATALOG_PARTS {
                doc.get_or_insert_map(*name);
            }
        }
        let roots: Vec<(String, Out)> = {
            let txn = doc.transact();
            txn.root_refs()
                .map(|(name, out)| (name.to_owned(), out))
                .collect()
        };
        let at = match self.docs.iter().position(|d| d.0 == id) {
            Some(i) => i,
            None => {
                self.docs.push((id, kind, doc.clone(), Vec::new()));
                self.docs.len() - 1
            }
        };
        for (name, out) in roots {
            if SKIP.contains(&name.as_str()) || self.docs[at].3.contains(&name) {
                continue;
            }
            match &out {
                Out::YMap(m) => self.mgr.expand_scope(doc, m),
                Out::YArray(a) => self.mgr.expand_scope(doc, a),
                Out::YText(t) => self.mgr.expand_scope(doc, t),
                Out::YXmlFragment(x) => self.mgr.expand_scope(doc, x),
                _ => continue,
            }
            self.docs[at].3.push(name);
        }
    }
}

impl Workspace {
    /// The documents Ctrl+Z covers, as they are now.
    fn undo_docs(&self) -> Vec<(Uuid, DocumentKind, Doc)> {
        let mut out = vec![(
            self.project.catalog_id(),
            DocumentKind::Catalog,
            self.catalog.doc().clone(),
        )];
        if let Some((id, b)) = &self.stripboard {
            out.push((*id, DocumentKind::Stripboard, b.doc().clone()));
        }
        for (id, doc) in &self.scripts {
            out.push((*id, DocumentKind::Script, doc.clone()));
        }
        out
    }

    /// Makes sure every document is watched. A document that was swapped
    /// for a fresh copy (rare: access refused, or the server's copy taken
    /// instead) starts the history over, since the old steps point at the
    /// old copy.
    pub(crate) fn undo_sync(&mut self) {
        let now = self.undo_docs();
        let stale = self.app_undo.as_ref().is_some_and(|u| {
            u.docs
                .iter()
                .any(|(id, _, doc, _)| !now.iter().any(|(i, _, d)| i == id && Doc::ptr_eq(d, doc)))
        });
        if stale || self.app_undo.is_none() {
            let paused = self
                .app_undo
                .as_ref()
                .map(|u| u.paused.clone())
                .unwrap_or_default();
            self.app_undo = Some(AppUndo::new(paused));
        }
        let u = self.app_undo.as_mut().expect("just made");
        for (id, kind, doc) in now {
            u.watch(id, kind, &doc);
        }
    }

    /// Call before each command that may change something.
    pub fn undo_begin(&mut self) {
        self.undo_sync();
        let u = self.app_undo.as_mut().expect("synced");
        u.mgr.reset();
        u.before = u.mgr.undo_stack().len();
    }

    /// Call after the command: whatever it changed becomes one step.
    pub fn undo_end(&mut self) {
        let Some(u) = self.app_undo.as_mut() else {
            return;
        };
        u.mgr.reset();
        let after = u.mgr.undo_stack().len();
        if after > u.before {
            u.undo.push(after - u.before);
            u.redo.clear();
        } else if after < u.before {
            // The history was cut short underneath us; start over.
            u.undo.clear();
            u.redo.clear();
        }
        u.before = after;
        self.undo_sync();
    }

    /// Pauses the history while a page with its own undo is open (the
    /// script editor), so its changes aren't stepped back from elsewhere.
    pub fn set_undo_paused(&mut self, paused: bool) {
        self.undo_sync();
        if let Some(u) = &self.app_undo {
            u.paused.store(paused, Ordering::SeqCst);
        }
    }

    pub fn can_undo(&self) -> bool {
        self.app_undo.as_ref().is_some_and(|u| !u.undo.is_empty())
    }

    pub fn can_redo(&self) -> bool {
        self.app_undo.as_ref().is_some_and(|u| !u.redo.is_empty())
    }

    /// Steps back the last change made on this computer. False when there
    /// was nothing to undo.
    pub fn undo(&mut self) -> Result<bool> {
        self.step(true)
    }

    /// Puts back the last change undone.
    pub fn redo(&mut self) -> Result<bool> {
        self.step(false)
    }

    fn step(&mut self, back: bool) -> Result<bool> {
        self.undo_sync();
        let u = self.app_undo.as_mut().expect("synced");
        let Some(n) = (if back { u.undo.pop() } else { u.redo.pop() }) else {
            return Ok(false);
        };
        u.mgr.reset();
        let paused = u.paused.swap(false, Ordering::SeqCst);
        let mut done = 0;
        for _ in 0..n {
            let ok = if back {
                u.mgr.undo_blocking()
            } else {
                u.mgr.redo_blocking()
            };
            if ok {
                done += 1;
            }
        }
        u.paused.store(paused, Ordering::SeqCst);
        u.mgr.reset();
        if done > 0 {
            if back {
                u.redo.push(done);
            } else {
                u.undo.push(done);
            }
        }
        u.before = u.mgr.undo_stack().len();
        let docs: Vec<(Uuid, DocumentKind)> = u.docs.iter().map(|d| (d.0, d.1)).collect();
        let mut result = Ok(());
        for (id, kind) in docs {
            if self.outbox.has_touched(id)
                && let Err(e) = self.commit(id, kind)
            {
                result = Err(e);
            }
        }
        self.reindex_pub()?;
        result.map(|_| done > 0)
    }
}

#[cfg(test)]
mod tests {
    use crate::people::CrewPatch;
    use crate::shots::ShotPatch;
    use crate::workspace::Workspace;

    fn cmd<T>(ws: &mut Workspace, f: impl FnOnce(&mut Workspace) -> T) -> T {
        ws.undo_begin();
        let out = f(ws);
        ws.undo_end();
        out
    }

    #[test]
    fn list_changes_step_back_and_forward() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "P").unwrap();
        assert!(!ws.undo().unwrap(), "nothing to undo yet");

        let crew = cmd(&mut ws, |ws| {
            ws.add_crew(&CrewPatch {
                name: Some("Ana".into()),
                role: Some("Gaffer".into()),
                ..Default::default()
            })
            .unwrap()
        });
        let id = crew[0].id;
        cmd(&mut ws, |ws| {
            ws.update_crew(
                id,
                &CrewPatch {
                    role: Some("Key grip".into()),
                    ..Default::default()
                },
            )
            .unwrap()
        });
        cmd(&mut ws, |ws| ws.remove_crew(id).unwrap());
        assert!(ws.crew().is_empty());

        assert!(ws.undo().unwrap());
        let back = ws.crew();
        assert_eq!(
            (back[0].id, back[0].role.as_str()),
            (id, "Key grip"),
            "same id, links still work"
        );
        assert!(ws.undo().unwrap());
        assert_eq!(ws.crew()[0].role, "Gaffer");
        assert!(ws.undo().unwrap());
        assert!(ws.crew().is_empty(), "the first add counts too");
        assert!(!ws.undo().unwrap());

        assert!(ws.redo().unwrap());
        assert!(ws.redo().unwrap());
        assert_eq!(ws.crew()[0].role, "Key grip");

        // Saved: a fresh open sees the redone state.
        drop(ws);
        let ws = Workspace::open(dir.path().join("p")).unwrap();
        assert_eq!(ws.crew()[0].role, "Key grip");
    }

    #[test]
    fn shots_come_back_in_place_and_paused_changes_stay() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "P").unwrap();
        ws.import_script("INT. KITCHEN - DAY\n\nHi.\n", "s")
            .unwrap();
        let sid = ws.all_strips()[0].sid.clone();
        for size in ["WS", "MS", "CU"] {
            cmd(&mut ws, |ws| {
                ws.add_shot(
                    &sid,
                    &ShotPatch {
                        size: Some(size.into()),
                        ..Default::default()
                    },
                )
                .unwrap()
            });
        }
        let middle = ws.shot_list()[0].shots[1].id;
        cmd(&mut ws, |ws| ws.remove_shot(middle).unwrap());
        assert!(ws.undo().unwrap());
        let shots = &ws.shot_list()[0].shots;
        assert_eq!(shots.len(), 3);
        assert_eq!(shots[1].id, middle, "back in the middle");
        assert_eq!(shots[1].size, "MS");

        // While paused (the script page), nothing new is recorded.
        ws.set_undo_paused(true);
        cmd(&mut ws, |ws| {
            ws.add_crew(&CrewPatch {
                name: Some("Bo".into()),
                ..Default::default()
            })
            .unwrap()
        });
        ws.set_undo_paused(false);
        assert!(ws.undo().unwrap());
        assert_eq!(ws.crew().len(), 1, "Bo was added while paused and stays");
        assert_eq!(
            ws.shot_list()[0].shots.len(),
            2,
            "the step before it (adding the third shot) was undone"
        );
    }

    #[test]
    fn stripboard_moves_undo() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "P").unwrap();
        ws.import_script("INT. A - DAY\n\nHi.\n\nINT. B - DAY\n\nHo.\n", "s")
            .unwrap();
        let board = cmd(&mut ws, |ws| ws.add_shoot_day("").unwrap());
        let day = board.days[0].id;
        let sid = ws.all_strips()[0].sid.clone();
        cmd(&mut ws, |ws| ws.move_strip(&sid, Some(day), 0).unwrap());
        assert_eq!(ws.board().days[0].strips.len(), 1);
        assert!(ws.undo().unwrap());
        assert!(ws.board().days[0].strips.is_empty());
        assert!(ws.undo().unwrap());
        assert!(ws.board().days.is_empty());
    }
}
