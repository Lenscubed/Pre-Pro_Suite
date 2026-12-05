//! Pre-Pro Suite sync: a small self-hosted server and the app's client.
//!
//! There is no official hosted service. A production runs the server itself:
//! from the producer's laptop ("Host from this computer"), in Docker on a
//! home or rented server, or as a plain binary.

pub mod alerts;
pub mod client;
pub mod net;
pub mod phone;
pub mod protocol;
pub mod server;

pub use alerts::{MailSettings, MailView};
pub use client::{ClientEvent, ClientHandle, Connection, connect};
pub use protocol::{ClientMsg, Member, Present, ServerMsg};
pub use server::{Server, ServerConfig};
