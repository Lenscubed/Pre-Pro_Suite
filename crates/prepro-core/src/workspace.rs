//! A workspace is an open project plus its loaded catalog and index: the one
//! object the app talks to. Every change is saved to disk before it returns.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yrs::updates::decoder::Decode;
use yrs::{Doc, ReadTxn, StateVector, Transact, Update};

use crate::catalog::{Catalog, Element, ElementPatch};
use crate::categories::CategoryStyle;
use crate::error::{Error, Result};
use crate::index::Index;
use crate::project::{DocumentKind, DocumentMeta, Project};
use crate::script::{self, Scene};
use crate::stripboard::Stripboard;
use crate::{docx, fdx, fountain, pdf, suggest};

pub struct Workspace {
    pub(crate) project: Project,
    pub(crate) catalog: Catalog,
    pub(crate) index: Index,
    /// Script documents loaded so far, kept in memory while the project is open.
    pub(crate) scripts: HashMap<Uuid, Doc>,
    /// The shooting schedule; created with the first shoot day.
    pub(crate) stripboard: Option<(Uuid, Stripboard)>,
    /// Local changes waiting to be sent to other computers.
    pub(crate) outbox: crate::sync::Outbox,
    /// Everyone's comments; created with the first comment.
    pub(crate) comments: Option<(Uuid, Doc)>,
    /// What this computer may change; `None` means everything.
    pub(crate) access: Option<crate::access::Access>,
    /// Ctrl+Z history for lists, tables, and the stripboard (memory only).
    pub(crate) app_undo: Option<crate::app_undo::AppUndo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryCount {
    pub category: CategoryStyle,
    pub count: u64,
}

/// What Production Home shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectSummary {
    pub title: String,
    pub path: String,
    pub documents: Vec<DocumentMeta>,
    /// Every palette category in order, with how many elements it has.
    pub categories: Vec<CategoryCount>,
    pub element_total: u64,
    /// Paperwork this computer may only look at (a shared project where the
    /// producer gave narrower access). Empty when everything is editable.
    pub read_only: Vec<DocumentKind>,
    /// The same, one kind of paperwork at a time.
    #[serde(default)]
    pub read_only_areas: Vec<crate::access::Area>,
    /// This person's access in plain words, when the project is shared
    /// through a server; `None` otherwise.
    pub access: Option<String>,
    /// Pro tools this production turned on.
    pub pro: crate::project::ProTools,
}

/// The result of importing a script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportResult {
    pub document: DocumentMeta,
    pub scenes: usize,
    pub suggestions: usize,
}

/// The result of importing a new draft of an existing script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportDraft {
    #[serde(flatten)]
    pub result: ImportResult,
    pub changes: script::DraftChanges,
}

/// One department list: elements of a category with where they appear.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepartmentItem {
    pub element: Element,
    pub scenes: Vec<String>,
    pub eighths: u32,
}

/// The visual effects category: work done in post, not on set.
pub const VISUAL_EFFECTS: &str = "visual_effects";

impl Workspace {
    pub fn create(root: impl AsRef<Path>, title: &str) -> Result<Self> {
        Self::load(Project::create(root, title)?)
    }

    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        Self::load(Project::open(root)?)
    }

    /// Makes a local copy of a project shared from another computer. It
    /// starts empty and fills in as changes arrive.
    pub fn create_from_manifest(
        root: impl AsRef<Path>,
        manifest: &crate::project::Manifest,
    ) -> Result<Self> {
        Self::load(Project::create_from_manifest(root, manifest)?)
    }

    /// Joins into a folder: an empty one gets a fresh copy; the folder of an
    /// earlier copy of the same production is opened again, so rejoining
    /// never makes a second copy.
    pub fn open_or_create_from_manifest(
        root: impl AsRef<Path>,
        manifest: &crate::project::Manifest,
    ) -> Result<Self> {
        let root = root.as_ref();
        if !root.join(crate::project::MANIFEST_FILE).is_file() {
            return Self::create_from_manifest(root, manifest);
        }
        let ws = Self::open(root)?;
        if ws.project.manifest().id != manifest.id {
            return Err(Error::Invalid(format!(
                "that folder holds a different production ({}); pick an empty folder or your copy of {}",
                ws.project.manifest().title,
                manifest.title
            )));
        }
        Ok(ws)
    }

    fn load(project: Project) -> Result<Self> {
        let catalog = Catalog::new(project.load_doc(project.catalog_id())?);
        let index = Index::open(&project.index_path())?;
        let outbox = crate::sync::Outbox::default();
        outbox.watch(project.catalog_id(), catalog.doc());
        let mut ws = Self {
            project,
            catalog,
            index,
            scripts: HashMap::new(),
            stripboard: None,
            outbox,
            comments: None,
            access: None,
            app_undo: None,
        };
        // A crew copy keeps its limits while offline.
        if let Ok(d) = crate::device::load(ws.project.root())
            && d.server.is_some()
        {
            ws.access = d.access;
        }
        ws.adopt_canonical_stripboard()?;
        ws.adopt_comments()?;
        let ids: Vec<Uuid> = ws.script_ids();
        for id in ids {
            let doc = ws.project.load_doc(id)?;
            ws.outbox.watch(id, &doc);
            ws.scripts.insert(id, doc);
        }
        ws.reindex()?;
        Ok(ws)
    }

    pub(crate) fn script_ids(&self) -> Vec<Uuid> {
        self.project
            .manifest()
            .documents
            .iter()
            .filter(|d| d.kind == DocumentKind::Script)
            .map(|d| d.id)
            .collect()
    }

    pub(crate) fn reindex_pub(&mut self) -> Result<()> {
        self.reindex()
    }

    fn reindex(&mut self) -> Result<()> {
        let scripts: Vec<(Uuid, Vec<Scene>)> = self
            .script_ids()
            .into_iter()
            .filter_map(|id| self.scripts.get(&id).map(|d| (id, script::scenes(d))))
            .collect();
        self.index
            .rebuild(&self.project, &self.catalog.elements(), &scripts)
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn summary(&self) -> Result<ProjectSummary> {
        let counts = self.index.counts_by_category()?;
        let count_of = |id: &str| counts.iter().find(|(c, _)| c == id).map_or(0, |(_, n)| *n);
        let categories: Vec<CategoryCount> = self
            .project
            .palette()
            .iter()
            .map(|c| CategoryCount {
                category: c.clone(),
                count: count_of(&c.id),
            })
            .collect();
        Ok(ProjectSummary {
            title: self.project.manifest().title.clone(),
            path: self.project.root().display().to_string(),
            documents: self.project.manifest().documents.clone(),
            element_total: counts.iter().map(|(_, n)| n).sum(),
            read_only: self.read_only_kinds(),
            read_only_areas: self.read_only_areas(),
            access: self.access.map(|a| a.describe()),
            pro: self.project.manifest().pro.clone(),
            categories,
        })
    }

    pub fn elements(&self) -> Vec<Element> {
        self.catalog.elements()
    }

    pub fn search_elements(&self, text: &str) -> Result<Vec<Element>> {
        let ids = self.index.search_elements(text)?;
        Ok(ids
            .iter()
            .filter_map(|id| Uuid::parse_str(id).ok())
            .filter_map(|id| self.catalog.get(id))
            .collect())
    }

    pub fn add_element(&mut self, category: &str, name: &str, notes: &str) -> Result<Element> {
        self.check_category(category)?;
        let element = self.catalog.add(category, name, notes)?;
        self.persist_catalog()?;
        Ok(element)
    }

    /// The catalog element with this category and name (ignoring case),
    /// created if it doesn't exist yet. Used when a tag is accepted.
    pub fn resolve_element(&mut self, category: &str, name: &str) -> Result<Element> {
        self.check_category(category)?;
        let wanted = name.trim();
        let found = self
            .catalog
            .elements()
            .into_iter()
            .find(|e| e.category == category && e.name.eq_ignore_ascii_case(wanted));
        let e = match found {
            Some(e) if e.from_script => return Ok(e),
            Some(e) => e,
            None => self.add_element(category, &crate::catalog::tidy_name(category, wanted), "")?,
        };
        self.update_element(
            e.id,
            &ElementPatch {
                from_script: Some(true),
                ..Default::default()
            },
        )
    }

    /// Elements that came from script tags but no script tags any more, so
    /// people can review them instead of losing track ("Not in the script").
    pub fn unused_elements(&self) -> Result<Vec<Uuid>> {
        let used: std::collections::HashSet<String> = self
            .index
            .element_usage()?
            .into_iter()
            .map(|u| u.element)
            .collect();
        // Also by name: a tag can point at an older copy of the element (a
        // rename, an earlier import), and it's still in the script.
        let named: std::collections::HashSet<(String, String)> = self
            .scripts
            .values()
            .flat_map(crate::script::scenes)
            .flat_map(|s| s.tags)
            .filter(|t| t.status == crate::script::TagStatus::Accepted)
            .flat_map(|t| {
                let c = t.category.clone();
                t.words
                    .iter()
                    .chain(std::iter::once(&t.name))
                    .map(|w| (c.clone(), crate::script::match_key(w)))
                    .collect::<Vec<_>>()
            })
            .collect();
        Ok(self
            .catalog
            .elements()
            .into_iter()
            .filter(|e| {
                e.from_script
                    && !used.contains(&e.id.to_string())
                    && !named.contains(&(e.category.clone(), crate::script::match_key(&e.name)))
            })
            .map(|e| e.id)
            .collect())
    }

    pub fn update_element(&mut self, id: Uuid, patch: &ElementPatch) -> Result<Element> {
        if let Some(c) = &patch.category {
            self.check_category(c)?;
        }
        let element = self.catalog.update(id, patch)?;
        self.persist_catalog()?;
        if patch.name.is_some() {
            self.rename_tags(id, &element.name)?;
        }
        Ok(element)
    }

    /// Gives every tag of an element its new tag name, in every script. The
    /// script's words stay as written.
    fn rename_tags(&mut self, element: Uuid, name: &str) -> Result<()> {
        let id = element.to_string();
        let scripts: Vec<Uuid> = self.scripts.keys().copied().collect();
        for s in scripts {
            let doc = self.script(s)?;
            let mut placements = Vec::new();
            for (i, b) in script::blocks(doc).iter().enumerate() {
                for sp in &b.spans {
                    let Some(tag) = &sp.tag else { continue };
                    if tag.element.as_deref() == Some(id.as_str()) && tag.name != name {
                        placements.push(script::Placement {
                            block: i,
                            start: sp.start,
                            len: sp.text.encode_utf16().count() as u32,
                            tag: script::Tag {
                                name: name.to_owned(),
                                ..tag.clone()
                            },
                        });
                    }
                }
            }
            if !placements.is_empty() {
                script::place_tags(doc, &placements);
                self.save_script(s)?;
            }
        }
        Ok(())
    }

    pub fn remove_element(&mut self, id: Uuid) -> Result<()> {
        if !self.catalog.remove(id) {
            return Err(Error::UnknownElement(id.to_string()));
        }
        self.persist_catalog()
    }

    pub fn add_document(&mut self, kind: DocumentKind, title: &str) -> Result<DocumentMeta> {
        self.require(kind)?;
        let meta = self.project.add_document(kind, title)?;
        if kind == DocumentKind::Script {
            self.scripts
                .insert(meta.id, self.project.load_doc(meta.id)?);
        }
        self.reindex()?;
        Ok(meta)
    }

    /// Deletes a script, on every computer the production syncs with. Its
    /// scenes leave the schedule and the scene counts; things in the
    /// breakdown lists stay, since they may be used elsewhere.
    pub fn remove_script(&mut self, id: Uuid) -> Result<()> {
        self.require(DocumentKind::Script)?;
        let kind = self
            .project
            .manifest()
            .documents
            .iter()
            .find(|d| d.id == id)
            .map(|d| d.kind);
        if kind != Some(DocumentKind::Script) {
            return Err(Error::Invalid("that script is already gone".into()));
        }
        self.project.remove_document(id)?;
        self.scripts.remove(&id);
        self.reindex()
    }

    /// Turns pro tools on or off for the whole production. Producer only
    /// when shared, like the palette.
    pub fn set_pro(&mut self, pro: crate::project::ProTools) -> Result<()> {
        self.require_producer()?;
        self.project.set_pro(pro)
    }

    /// Whether a pro feature is turned on for this production.
    pub fn pro_on(&self, key: &str) -> bool {
        self.project.manifest().pro.on(key)
    }

    pub fn set_palette(&mut self, palette: Vec<CategoryStyle>) -> Result<()> {
        self.require_producer()?;
        self.project.set_palette(palette)
    }

    /// Imports a screenplay (Fountain or Final Draft .fdx, detected from the
    /// text) as a new script document. The writer's text is stored exactly as
    /// parsed. Breakdown suggestions wait for "Find suggestions" (the word
    /// list and the model together), so nothing half-checked shows first.
    pub fn import_script(&mut self, source: &str, fallback_title: &str) -> Result<ImportResult> {
        self.require(DocumentKind::Script)?;
        let parsed = if fdx::looks_like_fdx(source) {
            fdx::parse(source)?
        } else {
            fountain::parse(source)
        };
        self.import_parsed(parsed, fallback_title)
    }

    /// Imports a script file of any kind we read: Fountain or plain text,
    /// Final Draft, PDF or Word.
    pub fn import_script_file(
        &mut self,
        bytes: &[u8],
        fallback_title: &str,
    ) -> Result<ImportResult> {
        self.require(DocumentKind::Script)?;
        if pdf::looks_like_pdf(bytes) {
            return self.import_parsed(pdf::parse(bytes)?, fallback_title);
        }
        if docx::looks_like_docx(bytes) {
            return self.import_parsed(docx::parse(bytes)?, fallback_title);
        }
        let text = match std::str::from_utf8(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes)) {
            Ok(t) => t.to_owned(),
            // Older text files: read them as Latin-1.
            Err(_) => bytes.iter().map(|&b| b as char).collect(),
        };
        self.import_script(&text, fallback_title)
    }

    /// Imports a new draft of an existing script from a file of any kind we
    /// read. Unchanged paragraphs keep their tags, matching scenes keep their
    /// place in schedules and shot lists. New text gets suggestions with the
    /// next "Find suggestions".
    pub fn import_draft_file(&mut self, id: Uuid, bytes: &[u8]) -> Result<ImportDraft> {
        self.require(DocumentKind::Script)?;
        let parsed = if pdf::looks_like_pdf(bytes) {
            pdf::parse(bytes)?
        } else if docx::looks_like_docx(bytes) {
            docx::parse(bytes)?
        } else {
            let text =
                match std::str::from_utf8(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes)) {
                    Ok(t) => t.to_owned(),
                    Err(_) => bytes.iter().map(|&b| b as char).collect(),
                };
            if fdx::looks_like_fdx(&text) {
                fdx::parse(&text)?
            } else {
                fountain::parse(&text)
            }
        };
        self.import_draft(id, parsed)
    }

    /// Imports a new draft of an existing script from Fountain or .fdx text.
    pub fn import_draft_text(&mut self, id: Uuid, source: &str) -> Result<ImportDraft> {
        self.import_draft_file(id, source.as_bytes())
    }

    fn import_draft(&mut self, id: Uuid, parsed: fountain::ParsedScript) -> Result<ImportDraft> {
        self.require(DocumentKind::Script)?;
        if parsed.elements.is_empty() {
            return Err(Error::Invalid(
                "that file has no screenplay text in it".into(),
            ));
        }
        let doc = self.script_doc(id)?;
        let rev = if self.pro_on("revisions") {
            crate::revisions::revisions(doc).pop().map(|r| r.id)
        } else {
            None
        };
        let changes = script::replace_draft(doc, &parsed, rev.as_deref());
        let suggestions = 0;
        self.save_script(id)?;
        let document = self
            .project
            .manifest()
            .documents
            .iter()
            .find(|d| d.id == id)
            .cloned()
            .ok_or_else(|| Error::UnknownDocument(id.to_string()))?;
        Ok(ImportDraft {
            result: ImportResult {
                document,
                scenes: script::scenes(&self.scripts[&id]).len(),
                suggestions,
            },
            changes,
        })
    }

    /// Starts an empty script to write from scratch: one blank scene heading
    /// for the writer to fill in.
    pub fn new_script(&mut self, title: &str) -> Result<ImportResult> {
        self.require(DocumentKind::Script)?;
        let parsed = fountain::ParsedScript {
            elements: vec![fountain::ScriptElement {
                kind: fountain::ElementKind::SceneHeading,
                text: String::new(),
                scene_number: None,
            }],
            ..Default::default()
        };
        let title = title.trim();
        self.add_script(parsed, if title.is_empty() { "Script" } else { title })
    }

    fn import_parsed(
        &mut self,
        parsed: fountain::ParsedScript,
        fallback_title: &str,
    ) -> Result<ImportResult> {
        if parsed.elements.is_empty() {
            return Err(Error::Invalid(
                "that file has no screenplay text in it".into(),
            ));
        }
        self.add_script(parsed, fallback_title)
    }

    fn add_script(
        &mut self,
        parsed: fountain::ParsedScript,
        fallback_title: &str,
    ) -> Result<ImportResult> {
        let title = parsed.title().unwrap_or(fallback_title).trim();
        let title = if title.is_empty() { "Script" } else { title };
        let meta = self.project.add_document(DocumentKind::Script, title)?;
        let doc = script::new_doc();
        script::write(&doc, &parsed);
        let palette = self.project.palette();
        let imported: Vec<script::Placement> = parsed
            .tags
            .iter()
            .map(|t| {
                let own = palette
                    .iter()
                    .find(|c| c.label.eq_ignore_ascii_case(t.category.trim()));
                let wanted = fdx::category_for(&t.category);
                let category = match own {
                    Some(c) => c.id.clone(),
                    None if palette.iter().any(|c| c.id == wanted) => wanted.to_owned(),
                    None => palette
                        .last()
                        .map_or_else(|| wanted.to_owned(), |c| c.id.clone()),
                };
                script::Placement {
                    block: t.element,
                    start: t.start,
                    len: t.len,
                    tag: script::Tag {
                        category,
                        name: t.label.trim().to_owned(),
                        element: None,
                        status: script::TagStatus::Suggested,
                        check: None,
                    },
                }
            })
            .collect();
        let imported = script::place_tags(&doc, &imported);
        self.outbox.watch(meta.id, &doc);
        self.outbox.announce(meta.id, &doc);
        self.scripts.insert(meta.id, doc);
        // Only tags the file itself carried (Final Draft's tagger).
        let suggestions = imported;
        self.save_script(meta.id)?;
        let scenes = script::scenes(&self.scripts[&meta.id]).len();
        Ok(ImportResult {
            document: meta,
            scenes,
            suggestions,
        })
    }

    /// The script as a Final Draft file, with accepted tags in Final
    /// Draft's tagger format so they carry over (and on to Movie Magic).
    pub fn export_fdx(&self, id: Uuid) -> Result<String> {
        let doc = self.script(id)?;
        let title = self
            .project
            .manifest()
            .documents
            .iter()
            .find(|d| d.id == id)
            .map_or_else(|| "Script".to_owned(), |d| d.title.clone());
        Ok(fdx::write(
            &title,
            &script::blocks(doc),
            self.project.palette(),
        ))
    }

    /// A script's paragraphs with their tags, as stored (for tools that
    /// measure tagging, like the model bake-off).
    pub fn script_blocks(&self, id: Uuid) -> Result<Vec<script::Block>> {
        Ok(script::blocks(self.script(id)?))
    }

    pub(crate) fn script(&self, id: Uuid) -> Result<&Doc> {
        self.scripts
            .get(&id)
            .ok_or_else(|| Error::UnknownDocument(id.to_string()))
    }

    /// The whole document as one Yjs update, for the editor to load.
    pub fn doc_state(&self, id: Uuid) -> Result<Vec<u8>> {
        Ok(self
            .script(id)?
            .transact()
            .encode_state_as_update_v1(&StateVector::default()))
    }

    /// Applies an update from the editor, saves it and refreshes the index.
    pub fn apply_update(&mut self, id: Uuid, update: &[u8]) -> Result<()> {
        let doc = self.script(id)?;
        let update = Update::decode_v1(update)
            .map_err(|_| Error::Invalid("the editor sent a damaged update".into()))?;
        doc.transact_mut().apply_update(update).map_err(|_| {
            Error::Invalid("the editor sent an update that could not be applied".into())
        })?;
        self.save_script(id)
    }

    /// Runs the suggester and returns the change as a Yjs update for the editor.
    pub fn suggest_tags(&mut self, id: Uuid) -> Result<(Vec<u8>, usize)> {
        let before = self.script(id)?.transact().state_vector();
        let n = self.suggest_in(id)?;
        let update = self
            .script(id)?
            .transact()
            .encode_state_as_update_v1(&before);
        self.save_script(id)?;
        Ok((update, n))
    }

    fn suggest_in(&mut self, id: Uuid) -> Result<usize> {
        let doc = self.script(id)?;
        let placements = suggest::suggest(
            &script::blocks(doc),
            &self.catalog.elements(),
            &script::rejected(doc),
        );
        Ok(script::place_tags(doc, &placements))
    }

    /// Lines in a script that hold every word of `query`.
    pub fn search_script(&self, id: Uuid, query: &str) -> Result<Vec<script::TextHit>> {
        Ok(script::search(self.script(id)?, query, 20))
    }

    pub fn scenes(&self, id: Uuid) -> Result<Vec<Scene>> {
        let synopses = self.synopses();
        let mut scenes = script::scenes(self.script(id)?);
        for s in &mut scenes {
            s.synopsis = synopses.get(&s.sid).cloned().unwrap_or_default();
        }
        Ok(scenes)
    }

    /// Accepted elements of a category, each with the scenes it appears in.
    /// Things done in post leave on-set lists; the visual effects list
    /// gathers them from every category.
    pub fn department(&self, category: &str) -> Result<Vec<DepartmentItem>> {
        self.check_category(category)?;
        let usage = self.index.element_usage()?;
        Ok(self
            .catalog
            .elements()
            .into_iter()
            .filter(|e| {
                if category == VISUAL_EFFECTS {
                    e.category == category || e.in_post
                } else {
                    e.category == category && !e.in_post
                }
            })
            .map(|element| {
                let u = usage.iter().find(|u| u.element == element.id.to_string());
                DepartmentItem {
                    scenes: u.map(|u| u.scenes.clone()).unwrap_or_default(),
                    eighths: u.map_or(0, |u| u.eighths),
                    element,
                }
            })
            .collect())
    }

    /// Ids of elements done in post: marked so, or in the visual effects
    /// category. They stay off on-set lists, equipment, and call sheet needs.
    pub(crate) fn post_elements(&self) -> std::collections::HashSet<String> {
        self.catalog
            .elements()
            .into_iter()
            .filter(|e| e.in_post || e.category == VISUAL_EFFECTS)
            .map(|e| e.id.to_string())
            .collect()
    }

    pub(crate) fn script_doc(&self, id: Uuid) -> Result<&Doc> {
        self.script(id)
    }

    pub(crate) fn save_script_pub(&mut self, id: Uuid) -> Result<()> {
        self.save_script(id)
    }

    fn save_script(&mut self, id: Uuid) -> Result<()> {
        self.script(id)?;
        let result = self.commit(id, DocumentKind::Script);
        self.reindex()?;
        result
    }

    fn check_category(&self, id: &str) -> Result<()> {
        if self.project.palette().iter().any(|c| c.id == id) {
            Ok(())
        } else {
            Err(Error::UnknownCategory(id.to_owned()))
        }
    }

    pub(crate) fn check_category_pub(&self, id: &str) -> Result<()> {
        self.check_category(id)
    }

    pub(crate) fn persist_catalog(&mut self) -> Result<()> {
        let result = self.commit(self.project.catalog_id(), DocumentKind::Catalog);
        self.reindex()?;
        result
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn rejoining_opens_the_earlier_copy_and_keeps_its_limits() {
        let dir = tempfile::tempdir().unwrap();
        let a = Workspace::create(dir.path().join("A"), "A").unwrap();
        let manifest = a.project().manifest().clone();
        let path = dir.path().join("B");
        let mut b = Workspace::open_or_create_from_manifest(&path, &manifest).unwrap();
        b.add_element("props", "Lamp", "").unwrap();
        let mut d = crate::device::load(&path).unwrap();
        d.server = Some(crate::device::ServerLink {
            url: "http://x".into(),
            token: "t".into(),
        });
        crate::device::save(&path, &d).unwrap();
        let crew = crate::access::Access {
            schedule: true,
            ..Default::default()
        };
        b.set_access(Some(crew));
        drop(b);
        let b = Workspace::open_or_create_from_manifest(&path, &manifest).unwrap();
        assert_eq!(b.elements().len(), 1, "the same copy, not a new one");
        assert_eq!(b.access(), Some(crew), "still crew while offline");
        let other = Workspace::create(dir.path().join("C"), "C").unwrap();
        let wrong = Workspace::open_or_create_from_manifest(dir.path().join("C"), &manifest);
        drop(other);
        assert!(matches!(wrong, Err(Error::Invalid(_))));
    }

    #[test]
    fn a_new_draft_keeps_unchanged_tags_and_scene_ids() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("D"), "D").unwrap();
        let first = "INT. KITCHEN - NIGHT\n\nMara holds a REVOLVER.\n\nEXT. ROAD - DAY\n\nDust.\n\nINT. BARN - DAY\n\nHay.\n";
        let id = ws.import_script(first, "s").unwrap().document.id;
        ws.suggest_tags(id).unwrap();
        let before = ws.scenes(id).unwrap();
        let tagged_before = before[0].tags.len();
        assert!(tagged_before > 0, "the word list tags the revolver");
        // The road scene is cut, the barn line changes, a new scene arrives.
        let second = "INT. KITCHEN - NIGHT\n\nMara holds a REVOLVER.\n\nINT. BARN - DAY\n\nHay and a pitchfork.\n\nEXT. FIELD - DAY\n\nWind.\n";
        let d = ws.import_draft_text(id, second).unwrap();
        assert_eq!(d.result.document.id, id);
        assert_eq!(d.changes.removed_scenes, 1);
        assert_eq!(d.changes.new_scenes, 1);
        assert_eq!(
            d.changes.changed, 3,
            "barn line, field heading, field action"
        );
        let after = ws.scenes(id).unwrap();
        assert_eq!(after.len(), 3);
        assert_eq!(after[0].sid, before[0].sid, "kitchen keeps its id");
        assert_eq!(after[1].sid, before[2].sid, "barn keeps its id");
        assert_eq!(after[1].number, before[2].number, "and its number");
        assert_eq!(
            after[2].number,
            format!("{}A", before[2].number),
            "new scenes number after the one before"
        );
        assert_eq!(after[0].tags.len(), tagged_before, "unchanged tags stay");
    }

    #[test]
    fn elements_from_tags_are_flagged_once_untagged() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("F"), "F").unwrap();
        let by_hand = ws.add_element("props", "Teapot", "").unwrap();
        // Accepting a tag resolves its element, which marks it as from the script.
        let tagged = ws.resolve_element("props", "Revolver").unwrap();
        assert!(tagged.from_script);
        // No script tags it now (say the line was cut): it's flagged; the
        // hand-made one never is.
        assert_eq!(ws.unused_elements().unwrap(), [tagged.id]);
        assert!(!ws.unused_elements().unwrap().contains(&by_hand.id));
        // Keeping it clears the flag.
        ws.update_element(
            tagged.id,
            &ElementPatch {
                from_script: Some(false),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(ws.unused_elements().unwrap().is_empty());
    }

    use super::*;

    #[test]
    fn renaming_an_element_renames_its_tags_not_the_words() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("R"), "R").unwrap();
        let id = ws
            .import_script("INT. KITCHEN - NIGHT\n\nMara holds a REVOLVER.\n", "s")
            .unwrap()
            .document
            .id;
        let gun = ws.resolve_element("props", "REVOLVER").unwrap();
        let doc = ws.script(id).unwrap();
        let blocks = script::blocks(doc);
        let (i, b) = blocks
            .iter()
            .enumerate()
            .find(|(_, b)| b.text.contains("REVOLVER"))
            .unwrap();
        let at = b.text.find("REVOLVER").unwrap() as u32;
        script::place_tags(
            doc,
            &[script::Placement {
                block: i,
                start: at,
                len: 8,
                tag: script::Tag {
                    category: "props".into(),
                    name: "REVOLVER".into(),
                    element: Some(gun.id.to_string()),
                    status: script::TagStatus::Accepted,
                    check: None,
                },
            }],
        );
        ws.save_script(id).unwrap();
        ws.update_element(
            gun.id,
            &ElementPatch {
                name: Some("Old revolver".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let tag = &ws.scenes(id).unwrap()[0].tags[0];
        assert_eq!(tag.name, "Old revolver");
        assert_eq!(tag.words, ["REVOLVER"]);
    }

    #[test]
    fn changes_survive_reopening_and_index_follows() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Short");
        let mut ws = Workspace::create(&root, "Short").unwrap();
        let gun = ws.add_element("props", "Revolver", "").unwrap();
        ws.add_element("props", "Lantern", "").unwrap();
        ws.add_element("cast", "MARA", "").unwrap();
        assert!(matches!(
            ws.add_element("dialogue", "x", ""),
            Err(Error::UnknownCategory(_))
        ));
        ws.remove_element(gun.id).unwrap();
        drop(ws);

        // Delete the index: it must come back from the documents.
        std::fs::remove_file(root.join(".index/index.sqlite")).unwrap();
        let ws = Workspace::open(&root).unwrap();
        let s = ws.summary().unwrap();
        assert_eq!(s.title, "Short");
        assert_eq!(s.element_total, 2);
        assert_eq!(s.categories.len(), 13);
        let props = s
            .categories
            .iter()
            .find(|c| c.category.id == "props")
            .unwrap();
        assert_eq!(props.count, 1);
        assert_eq!(ws.search_elements("lant").unwrap()[0].name, "Lantern");
    }

    const SCRIPT: &str = "Title: Short\n\nINT. KITCHEN - NIGHT\n\nMARA lifts the REVOLVER.\n\nMARA\nNot tonight.\n\nEXT. STREET - NIGHT\n\nMARA runs. The REVOLVER is gone.\n";

    #[test]
    fn import_suggest_accept_and_department_lists() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Short");
        let mut ws = Workspace::create(&root, "Short").unwrap();
        let r = ws.import_script(SCRIPT, "fallback").unwrap();
        assert_eq!(r.document.title, "Short");
        assert_eq!(r.scenes, 2);
        // Importing suggests nothing; "Find suggestions" does.
        assert_eq!(r.suggestions, 0);
        let id = r.document.id;
        let (_, n) = ws.suggest_tags(id).unwrap();
        assert!(n >= 4, "got {n}");

        // Suggestions aren't in department lists until accepted.
        let gun = ws.resolve_element("props", "revolver").unwrap();
        assert_eq!(ws.resolve_element("props", "REVOLVER").unwrap().id, gun.id);
        assert!(ws.department("props").unwrap()[0].scenes.is_empty());

        // Accept every REVOLVER tag the way the editor does: a Yjs edit.
        let editor = script::new_doc();
        editor
            .transact_mut()
            .apply_update(Update::decode_v1(&ws.doc_state(id).unwrap()).unwrap())
            .unwrap();
        let before = editor.transact().state_vector();
        let placements: Vec<script::Placement> = script::blocks(&editor)
            .iter()
            .enumerate()
            .flat_map(|(i, b)| {
                b.spans
                    .iter()
                    .filter(|s| s.text == "REVOLVER")
                    .map(move |s| script::Placement {
                        block: i,
                        start: s.start,
                        len: 8,
                        tag: script::Tag {
                            category: "props".into(),
                            name: "REVOLVER".into(),
                            element: Some(gun.id.to_string()),
                            status: script::TagStatus::Accepted,
                            check: None,
                        },
                    })
            })
            .collect();
        assert_eq!(script::place_tags(&editor, &placements), 2);
        let update = editor.transact().encode_state_as_update_v1(&before);
        ws.apply_update(id, &update).unwrap();

        let props = ws.department("props").unwrap();
        assert_eq!(props[0].element.name, "Revolver");
        assert_eq!(props[0].scenes, vec!["1", "2"]);

        // Accepted tags travel through Final Draft and come back as
        // suggestions in the right category.
        let fdx_text = ws.export_fdx(id).unwrap();
        assert!(fdx_text.contains("TagNumber=\"1\""));
        let back = ws.import_script(&fdx_text, "x").unwrap();
        assert_eq!(back.document.title, "Short");
        let blocks = script::blocks(ws.script(back.document.id).unwrap());
        let tagged: Vec<_> = blocks
            .iter()
            .flat_map(|b| b.spans.iter())
            .filter_map(|s| s.tag.as_ref().map(|t| (s.text.as_str(), t)))
            .filter(|(text, _)| *text == "REVOLVER")
            .collect();
        assert_eq!(tagged.len(), 2);
        assert!(
            tagged
                .iter()
                .all(|(_, t)| t.category == "props" && t.status == script::TagStatus::Suggested)
        );

        // Everything survives reopening.
        drop(ws);
        let ws = Workspace::open(&root).unwrap();
        assert_eq!(ws.department("props").unwrap()[0].scenes, vec!["1", "2"]);
        let scenes = ws.scenes(id).unwrap();
        assert!(
            scenes[0]
                .tags
                .iter()
                .any(|t| t.name == "REVOLVER" && t.status == script::TagStatus::Accepted)
        );
    }

    #[test]
    fn new_script_starts_with_one_blank_scene() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("Short"), "Short").unwrap();
        let r = ws.new_script("  ").unwrap();
        assert_eq!(r.document.title, "Script");
        assert_eq!(r.scenes, 1);
        assert_eq!(r.suggestions, 0);
        let scenes = ws.scenes(r.document.id).unwrap();
        assert_eq!(scenes.len(), 1);
        assert_eq!(scenes[0].number, "1");
    }

    #[test]
    fn suggesting_twice_adds_nothing_and_empty_files_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("S"), "S").unwrap();
        let r = ws.import_script(SCRIPT, "x").unwrap();
        let (_, n) = ws.suggest_tags(r.document.id).unwrap();
        assert!(n > 0);
        let (_, n) = ws.suggest_tags(r.document.id).unwrap();
        assert_eq!(n, 0);
        assert!(ws.import_script("   \n\n", "x").is_err());
    }
}
