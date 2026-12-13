//! Messages between the app and a sync server, sent as JSON text over one
//! WebSocket per open project. Yjs updates and state vectors travel as
//! base64. Keeping it JSON makes the server easy to inspect and debug.

use std::collections::BTreeMap;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use prepro_core::{Access, Manifest, Uuid};

use crate::alerts::{MailSettings, MailView};
use serde::{Deserialize, Serialize};

/// Bumped when the protocol changes in a way an older app can't follow.
pub const PROTOCOL: u32 = 1;

pub fn encode(bytes: &[u8]) -> String {
    B64.encode(bytes)
}

pub fn decode(text: &str) -> Option<Vec<u8>> {
    B64.decode(text).ok()
}

/// A person on the server's crew list, as the producer sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub id: Uuid,
    pub name: String,
    #[serde(default)]
    pub email: String,
    /// Their crew role, e.g. "Gaffer". It sets their starting access.
    #[serde(default)]
    pub role: String,
    pub access: Access,
    /// Their personal invite link; whoever has it can sign in as them.
    pub link: String,
    /// Wants an email when the schedule or call sheets change.
    #[serde(default = "yes")]
    pub alerts: bool,
    /// When they first signed in with their link, RFC 3339; `None` while
    /// they're invited but haven't joined yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joined: Option<String>,
}

fn yes() -> bool {
    true
}

/// Who is connected right now, and where in the app they are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Present {
    pub member: Uuid,
    pub name: String,
    /// A screen key such as "script", "stripboard" or "call_sheets".
    pub place: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum ClientMsg {
    /// First message on a new connection.
    Hello {
        token: String,
        device: Uuid,
        protocol: u32,
    },
    /// Puts a project on the server for the first time and makes the sender
    /// its producer. Needs the server's setup code. The reply is `Created`;
    /// then the app says `Hello` with its new token.
    CreateProject {
        setup_code: String,
        owner_name: String,
        owner_email: String,
        manifest: Manifest,
    },
    Manifest {
        manifest: Manifest,
    },
    /// The sender's state vectors; the server answers with what it lacks.
    Sync {
        svs: BTreeMap<Uuid, String>,
    },
    Update {
        doc: Uuid,
        data: String,
    },
    Presence {
        place: String,
    },
    /// Where the sender's cursor is in a document: a Yjs awareness update,
    /// base64. Relayed to everyone else, never stored.
    Cursor {
        doc: Uuid,
        data: String,
    },
    /// Anyone: changes their own name (say, adding a last name), so they
    /// stay the same person everywhere.
    Rename {
        name: String,
    },
    /// Producer only: the crew list.
    Members,
    /// Producer only.
    Invite {
        name: String,
        email: String,
        role: String,
        /// Leave out to use the role's starting access.
        #[serde(default)]
        access: Option<Access>,
    },
    /// Producer only.
    UpdateMember {
        member: Uuid,
        name: Option<String>,
        email: Option<String>,
        /// A new role. Without `access`, their access resets to the role's.
        #[serde(default)]
        role: Option<String>,
        access: Option<Access>,
        alerts: Option<bool>,
    },
    /// Producer only. Their link stops working at once.
    RemoveMember {
        member: Uuid,
    },
    /// Producer only: replaces a member's link with a new one, for a link
    /// that was shared by mistake.
    NewLink {
        member: Uuid,
    },
    /// Producer only: the email account alerts go out from.
    GetMail,
    /// Producer only. An empty password keeps the saved one.
    SetMail {
        settings: Option<MailSettings>,
    },
    /// Producer only: sends a test email.
    TestMail {
        to: String,
    },
    /// Producer only: emails someone their invite link (the producer is
    /// asked each time).
    SendInvite {
        member: Uuid,
    },
    /// Pictures (blob hashes) this computer has; the server answers with
    /// the ones it wants.
    HaveBlobs {
        hashes: Vec<String>,
    },
    PutBlob {
        hash: String,
        data: String,
    },
    /// Asks for pictures this computer is missing.
    GetBlobs {
        hashes: Vec<String>,
    },
    /// Producer only: lets in someone who asked to join on the same Wi-Fi,
    /// with this job (its starting access), or turns them away (`None`).
    Answer {
        knock: Uuid,
        role: Option<String>,
        /// Someone on the team chart this is: they come in under that name
        /// (and that person's link, if they were invited), never as a copy.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<String>,
    },
}

/// Someone on the same Wi-Fi asking to join, as producers see it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnockView {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum ServerMsg {
    Welcome {
        member: Uuid,
        name: String,
        access: Access,
        manifest: Manifest,
        /// The server's state vectors, so the app sends only what's missing.
        svs: BTreeMap<Uuid, String>,
        /// The server's own name for itself, shown in the app.
        server: String,
    },
    Created {
        token: String,
        link: String,
    },
    Manifest {
        manifest: Manifest,
    },
    Update {
        doc: Uuid,
        data: String,
    },
    /// A change was refused. `snapshot` is the server's copy of the
    /// document, which replaces the local one.
    Denied {
        doc: Option<Uuid>,
        reason: String,
        snapshot: Option<String>,
    },
    /// This person's access changed while connected.
    Access {
        access: Access,
    },
    Presence {
        people: Vec<Present>,
    },
    /// Someone else's cursor moved (see `ClientMsg::Cursor`).
    Cursor {
        doc: Uuid,
        data: String,
    },
    Members {
        members: Vec<Member>,
    },
    Mail {
        settings: Option<MailView>,
    },
    MailSent {
        ok: bool,
        message: String,
    },
    /// Something went wrong; the connection closes after this if `fatal`.
    Error {
        reason: String,
        fatal: bool,
    },
    /// Pictures the server lacks; the app uploads them.
    WantBlobs {
        hashes: Vec<String>,
    },
    Blob {
        hash: String,
        data: String,
    },
    /// Someone uploaded a picture; ask for it if it's still missing.
    BlobReady {
        hash: String,
    },
    /// Producers only: people waiting to be let in.
    Knocks {
        knocks: Vec<KnockView>,
    },
}
