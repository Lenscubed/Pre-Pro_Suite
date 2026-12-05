//! A workspace is an open project plus its loaded catalog and index: the one
//! object the app talks to. Every change is saved to disk before it returns.

use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::catalog::{Catalog, Element, ElementPatch};
use crate::categories::CategoryStyle;
use crate::error::{Error, Result};
use crate::index::Index;
use crate::project::{DocumentKind, DocumentMeta, Project};

pub struct Workspace {
    project: Project,
    catalog: Catalog,
    index: Index,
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
}

impl Workspace {
    pub fn create(root: impl AsRef<Path>, title: &str) -> Result<Self> {
        Self::load(Project::create(root, title)?)
    }

    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        Self::load(Project::open(root)?)
    }

    fn load(project: Project) -> Result<Self> {
        let catalog = Catalog::new(project.load_doc(project.catalog_id())?);
        let mut index = Index::open(&project.index_path())?;
        index.rebuild(&project, &catalog.elements())?;
        Ok(Self {
            project,
            catalog,
            index,
        })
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

    pub fn update_element(&mut self, id: Uuid, patch: &ElementPatch) -> Result<Element> {
        if let Some(c) = &patch.category {
            self.check_category(c)?;
        }
        let element = self.catalog.update(id, patch)?;
        self.persist_catalog()?;
        Ok(element)
    }

    pub fn remove_element(&mut self, id: Uuid) -> Result<()> {
        if !self.catalog.remove(id) {
            return Err(Error::UnknownElement(id.to_string()));
        }
        self.persist_catalog()
    }

    pub fn add_document(&mut self, kind: DocumentKind, title: &str) -> Result<DocumentMeta> {
        let meta = self.project.add_document(kind, title)?;
        self.index
            .rebuild(&self.project, &self.catalog.elements())?;
        Ok(meta)
    }

    pub fn set_palette(&mut self, palette: Vec<CategoryStyle>) -> Result<()> {
        self.project.set_palette(palette)
    }

    fn check_category(&self, id: &str) -> Result<()> {
        if self.project.palette().iter().any(|c| c.id == id) {
            Ok(())
        } else {
            Err(Error::UnknownCategory(id.to_owned()))
        }
    }

    fn persist_catalog(&mut self) -> Result<()> {
        self.project
            .save_doc(self.project.catalog_id(), self.catalog.doc())?;
        self.index.rebuild(&self.project, &self.catalog.elements())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(s.categories.len(), 12);
        let props = s
            .categories
            .iter()
            .find(|c| c.category.id == "props")
            .unwrap();
        assert_eq!(props.count, 1);
        assert_eq!(ws.search_elements("lant").unwrap()[0].name, "Lantern");
    }
}
