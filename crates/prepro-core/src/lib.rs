//! Core of Pre-Pro Suite.
//!
//! Everything that touches the disk, the shared documents or the query index
//! lives here, with no dependency on the desktop shell. The Tauri app is a thin
//! layer of commands over [`Workspace`].
//!
//! Ground rule for this crate and everything built on it: the app never
//! generates story content. It stores, links and labels what people write.

pub mod access;
pub mod blobs;
pub mod board;
pub mod callsheet;
pub mod catalog;
pub mod categories;
pub mod clashes;
pub mod comments;
pub mod device;
pub mod docx;
pub mod dood;
pub mod episodes;
pub mod equipment;
pub mod error;
pub mod exhibit_g;
pub mod fdx;
pub mod folder;
pub mod fountain;
pub mod geo;
pub mod images;
pub mod index;
pub mod layout;
pub mod lexicon;
pub mod model_tags;
pub mod overheads;
pub mod packets;
pub mod paging;
pub mod pdf;
pub mod people;
pub mod production;
pub mod profile;
pub mod project;
pub mod published;
pub mod report;
pub mod rest;
pub mod review_stats;
pub mod revisions;
pub mod sample;
pub mod schedule_versions;
pub mod script;
pub mod sheet_import;
pub mod sheets;
pub mod shots;
pub mod storyboard;
pub mod stripboard;
pub mod suggest;
pub mod sync;
pub mod undo_delete;
pub mod versions;
pub mod workspace;

pub use access::{Access, Area, CrewRole, crew_roles};
pub use board::{Board, BoardDay, BoardStrip, SceneStrip};
pub use callsheet::{
    AutoCalls, CallSheet, CallTimes, CallTimesPatch, CastCall, CastCallPatch, CrewCall, DayNeeds,
    DayPlan, SunTimes, auto_calls,
};
pub use catalog::{Catalog, Element, tidy_name};
pub use categories::{CategoryStyle, Marking, default_palette};
pub use comments::{Comment, NewComment};
pub use device::{DeviceSettings, ServerLink};
pub use dood::{DayOutOfDays, DoodDay, DoodMark, DoodRow};
pub use episodes::Episode;
pub use equipment::{EquipmentItem, EquipmentPatch};
pub use error::{Error, Result};
pub use exhibit_g::{ActorTimes, ActorTimesPatch, ExhibitG};
pub use folder::{FolderStatus, FolderSync, SharedProject};
pub use images::{RefImage, image_mime};
pub use index::ElementUsage;
pub use model_tags::{ModelCategory, ModelLabel, ModelOutcome, ModelPhrase, ModelScene};
pub use overheads::{Overhead, OverheadGear, OverheadPatch};
pub use packets::{LocationPacket, PacketDay};
pub use people::{CastMember, CastPatch, CrewMember, CrewPatch, Location, LocationPatch};
pub use production::{ContactSheet, KeyContact, ProductionInfo, ProductionInfoPatch};
pub use profile::{Profile, ProfilePatch};
pub use project::{
    DocumentKind, DocumentMeta, Manifest, ProFeature, ProTools, Project, pro_features,
};
pub use published::{Opened, PublishedSheet, PublishedVersion, Publishing};
pub use report::{
    ActualTimes, DailyReport, DailyReportPatch, ReportCast, ReportScene, SceneStatus,
};
pub use rest::{RestRules, ScheduleWarning};
pub use review_stats::ReviewStat;
pub use revisions::Revision;
pub use schedule_versions::{SceneChange, ScheduleCompare, ScheduleVersion, ScheduleVersions};
pub use script::{Scene, SceneTag, TagStatus};
pub use shots::{SceneShots, Shot, ShotPatch};
pub use storyboard::Frame;
pub use stripboard::{DayPatch, ShootDay, Strip};
pub use sync::Applied;
pub use uuid::Uuid;
pub use workspace::{
    CategoryCount, DepartmentItem, ImportDraft, ImportResult, ProjectSummary, Workspace,
};
