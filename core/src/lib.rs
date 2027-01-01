//! The core of chaoz: one store of items in SQLite, with the data that sync needs.
//!
//! - An item is a note or a node of an outline (ADR-002). Its text is Markdown.
//! - The tree changes only through move operations (ADR-004). Delete is a move to the trash.
//! - The text of each item has one Loro document, so that two devices can merge it.
//! - Each change has a hybrid logical clock timestamp and a device id.
//! - SQLite holds the current text, tree, and fields for reading and search (ADR-001).
//! - The note is the unit of sync (ADR-029): the store exports and imports the changes of one
//!   note as a batch. Pin, archive, and the place in the list are personal data with a batch of
//!   their own. A batch has a compact binary form for the wire.
//! - A version is the content of one note at one point. A restore makes new changes (F034).

mod attach;
mod backup;
mod batch;
mod chunks;
mod error;
pub mod gamedata;
mod help;
mod hlc;
mod id;
pub mod keys;
pub mod markdown;
mod notes;
mod outline_text;
mod peer;
mod search;
mod store;
mod version;
mod wire;

pub use backup::BackupSummary;
pub use attach::{
    ATTACHMENT_SCHEME, Attachment, AttachmentFiles, DirectoryFiles, Expired, Purged, archive_kind, archive_names, attachment_refs, expiring_line, expiring_refs,
    sniff_mime, utc_minute, valid_attachment_hash,
};
pub use batch::{Batch, ImportReport, Source, StateOp, TakeBack, TextOp};
pub use error::{Error, Result};
pub use help::{HelpRequest, RequestState};
pub use hlc::{Clock, MAX_AHEAD_MS, Stamp, wall_ms};
pub use id::ItemId;
pub use outline_text::{OutlineLine, parse_outline};
pub use notes::{Flag, GAME_TAG, MEMORY_TAG, NoteFilter, PersonalBatch, PersonalOp, PersonalValue, Reminder};
pub use peer::{PeerState, ShareMark, ShareRole};
pub use search::{Order, Search, SearchHit, SearchOptions};
pub use version::{Author, DiffLine, NoteContent, RestoreReport, VersionInfo, VersionItem, diff_lines};
pub use wire::WIRE_VERSION;
pub use store::{Item, MergeReport, MoveOp, Options, Position, State, Store, TextChange};
