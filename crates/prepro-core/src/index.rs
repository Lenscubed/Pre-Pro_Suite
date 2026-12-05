//! The query index: a SQLite copy of the documents, built for fast lookups
//! across documents ("every scene with the revolver", "counts per category").
//!
//! The Yjs documents are the truth. The index can be deleted at any time and
//! is rebuilt from them, so it never needs migrating: a schema change just
//! bumps `SCHEMA_VERSION` and the next open starts fresh.

use std::fs;
use std::path::Path;

use rusqlite::{Connection, params};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::catalog::Element;
use crate::error::{IoContext, Result};
use crate::project::Project;
use crate::script::{Scene, TagStatus};

const SCHEMA_VERSION: i64 = 2;

/// The scenes an element appears in, for department lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElementUsage {
    pub element: String,
    /// Scene numbers in script order.
    pub scenes: Vec<String>,
    /// Total page eighths of those scenes.
    pub eighths: u32,
}

pub struct Index {
    conn: Connection,
}

impl Index {
    /// Opens the index at `path`, starting fresh if it is missing, from an
    /// older schema or unreadable.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).at(dir)?;
        }
        match Self::try_open(path) {
            Ok(index) => Ok(index),
            Err(_) => {
                let _ = fs::remove_file(path);
                Self::try_open(path)
            }
        }
    }

    /// An index that lives only in memory; for tests and previews.
    pub fn in_memory() -> Result<Self> {
        let index = Self {
            conn: Connection::open_in_memory()?,
        };
        index.create_schema()?;
        Ok(index)
    }

    fn try_open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let index = Self { conn };
        if version != SCHEMA_VERSION {
            index
                .conn
                .execute_batch("DROP TABLE IF EXISTS documents; DROP TABLE IF EXISTS elements;")?;
            index.create_schema()?;
        }
        Ok(index)
    }

    fn create_schema(&self) -> Result<()> {
        self.conn.execute_batch(&format!(
            "CREATE TABLE IF NOT EXISTS documents (
                 id TEXT PRIMARY KEY, kind TEXT NOT NULL, title TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS elements (
                 id TEXT PRIMARY KEY, category TEXT NOT NULL,
                 name TEXT NOT NULL, notes TEXT NOT NULL);
             CREATE INDEX IF NOT EXISTS elements_by_category ON elements(category);
             CREATE TABLE IF NOT EXISTS scenes (
                 doc TEXT NOT NULL, sid TEXT NOT NULL, ord INTEGER NOT NULL, number TEXT NOT NULL,
                 heading TEXT NOT NULL, int_ext TEXT, set_name TEXT NOT NULL, time TEXT, eighths INTEGER NOT NULL,
                 PRIMARY KEY (doc, sid));
             CREATE TABLE IF NOT EXISTS scene_tags (
                 doc TEXT NOT NULL, sid TEXT NOT NULL, category TEXT NOT NULL, name TEXT NOT NULL,
                 element TEXT, accepted INTEGER NOT NULL);
             CREATE INDEX IF NOT EXISTS scene_tags_by_element ON scene_tags(element);
             PRAGMA user_version = {SCHEMA_VERSION};"
        ))?;
        Ok(())
    }

    /// Replaces the whole index with the current documents, in one transaction.
    pub fn rebuild(
        &mut self,
        project: &Project,
        elements: &[Element],
        scripts: &[(Uuid, Vec<Scene>)],
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        for table in ["documents", "elements", "scenes", "scene_tags"] {
            tx.execute(&format!("DELETE FROM {table}"), [])?;
        }
        {
            let mut ins =
                tx.prepare("INSERT INTO documents (id, kind, title) VALUES (?1, ?2, ?3)")?;
            for d in &project.manifest().documents {
                let kind = serde_json::to_value(d.kind)?;
                ins.execute(params![
                    d.id.to_string(),
                    kind.as_str().unwrap_or_default(),
                    d.title
                ])?;
            }
            let mut ins = tx.prepare(
                "INSERT INTO elements (id, category, name, notes) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for e in elements {
                ins.execute(params![e.id.to_string(), e.category, e.name, e.notes])?;
            }
            let mut scene = tx.prepare(
                "INSERT OR REPLACE INTO scenes (doc, sid, ord, number, heading, int_ext, set_name, time, eighths)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            let mut tag = tx.prepare(
                "INSERT INTO scene_tags (doc, sid, category, name, element, accepted) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for (doc, scenes) in scripts {
                let doc = doc.to_string();
                for (ord, s) in scenes.iter().enumerate() {
                    scene.execute(params![
                        doc, s.sid, ord as i64, s.number, s.heading, s.int_ext, s.set, s.time,
                        s.eighths
                    ])?;
                    for t in &s.tags {
                        tag.execute(params![
                            doc,
                            s.sid,
                            t.category,
                            t.name,
                            t.element,
                            (t.status == TagStatus::Accepted) as i64
                        ])?;
                    }
                }
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Number of elements per category id.
    pub fn counts_by_category(&self) -> Result<Vec<(String, u64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT category, COUNT(*) FROM elements GROUP BY category ORDER BY category",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as u64))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Where each catalog element is used: accepted tags, by scene, in script order.
    pub fn element_usage(&self) -> Result<Vec<ElementUsage>> {
        let mut stmt = self.conn.prepare(
            "SELECT t.element, s.number, s.eighths FROM scene_tags t
             JOIN scenes s ON s.doc = t.doc AND s.sid = t.sid
             WHERE t.accepted = 1 AND t.element IS NOT NULL
             ORDER BY t.element, s.doc, s.ord",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        let mut out: Vec<ElementUsage> = Vec::new();
        for row in rows {
            let (element, number, eighths) = row?;
            match out.last_mut() {
                Some(u) if u.element == element => {
                    if !u.scenes.contains(&number) {
                        u.scenes.push(number);
                        u.eighths += eighths as u32;
                    }
                }
                _ => out.push(ElementUsage {
                    element,
                    scenes: vec![number],
                    eighths: eighths as u32,
                }),
            }
        }
        Ok(out)
    }

    /// Element ids whose name contains `text`, ignoring case.
    pub fn search_elements(&self, text: &str) -> Result<Vec<String>> {
        let pattern = format!(
            "%{}%",
            text.trim()
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        );
        let mut stmt = self.conn.prepare(
            "SELECT id FROM elements WHERE name LIKE ?1 ESCAPE '\\' ORDER BY name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([pattern], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use yrs::Doc;

    #[test]
    fn rebuild_counts_and_search() {
        let dir = tempfile::tempdir().unwrap();
        let project = Project::create(dir.path(), "X").unwrap();
        let c = Catalog::new(Doc::new());
        c.add("props", "Revolver", "").unwrap();
        c.add("props", "Pocket watch", "").unwrap();
        c.add("wardrobe", "100% wool coat", "").unwrap();

        let mut index = Index::open(&project.index_path()).unwrap();
        index.rebuild(&project, &c.elements(), &[]).unwrap();
        assert_eq!(
            index.counts_by_category().unwrap(),
            vec![("props".to_string(), 2), ("wardrobe".to_string(), 1)]
        );
        assert_eq!(index.search_elements("WATCH").unwrap().len(), 1);
        assert_eq!(index.search_elements("100%").unwrap().len(), 1);
        assert_eq!(index.search_elements("%").unwrap().len(), 1);

        // Rebuilding replaces rather than appends.
        index.rebuild(&project, &[], &[]).unwrap();
        assert!(index.counts_by_category().unwrap().is_empty());
    }

    #[test]
    fn damaged_index_starts_fresh() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("index.sqlite");
        fs::write(&path, b"not a database at all, just junk bytes....").unwrap();
        let index = Index::open(&path).unwrap();
        assert!(index.counts_by_category().unwrap().is_empty());
    }
}
