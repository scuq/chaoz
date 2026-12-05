//! The core of chaoz: one store of items in SQLite, with the data that sync needs.
//!
//! - An item is a note or a node of an outline (ADR-002). Its text is Markdown.
//! - The tree changes only through move operations (ADR-004). Delete is a move to the trash.
//! - The text of each item has one Loro document, so that two devices can merge it.
//! - Each change has a hybrid logical clock timestamp and a device id.
//! - SQLite holds the current text, tree, and fields for reading and search (ADR-001).

mod chunks;
mod error;
mod hlc;
mod id;
pub mod keys;
pub mod markdown;
mod notes;
mod search;
mod store;

pub use error::{Error, Result};
pub use hlc::{Clock, MAX_AHEAD_MS, Stamp, wall_ms};
pub use id::ItemId;
pub use notes::{Flag, NoteFilter};
pub use search::{Order, Search, SearchHit, SearchOptions};
pub use store::{Item, MergeReport, MoveOp, Options, Position, State, Store, TextChange};
