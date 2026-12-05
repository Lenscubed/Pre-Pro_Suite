use std::path::PathBuf;

/// Errors from the core. Messages are written for people, since the UI shows them.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not read or write {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{0} is not a Pre-Pro Suite project folder (no project.prepro.json)")]
    NotAProject(PathBuf),
    #[error("{0} already exists and is not empty; pick an empty or new folder")]
    FolderNotEmpty(PathBuf),
    #[error(
        "this project was saved by a newer version of Pre-Pro Suite (format {found}, this app reads up to {supported})"
    )]
    NewerFormat { found: u32, supported: u32 },
    #[error("the project file is damaged: {0}")]
    BadManifest(#[from] serde_json::Error),
    #[error("the document {0} is damaged and could not be loaded")]
    BadDocument(String),
    #[error("no document with id {0} in this project")]
    UnknownDocument(String),
    #[error("unknown breakdown category \"{0}\"")]
    UnknownCategory(String),
    #[error("no element with id {0}")]
    UnknownElement(String),
    #[error("{0}")]
    Invalid(String),
    /// This computer may look at the document but not change it.
    #[error("{0}")]
    ReadOnly(String),
    #[error("index error: {0}")]
    Index(#[from] rusqlite::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) trait IoContext<T> {
    fn at(self, path: impl Into<PathBuf>) -> Result<T>;
}

impl<T> IoContext<T> for std::io::Result<T> {
    fn at(self, path: impl Into<PathBuf>) -> Result<T> {
        self.map_err(|source| Error::Io {
            path: path.into(),
            source,
        })
    }
}
