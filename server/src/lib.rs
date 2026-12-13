//! The server of chaoz (ADR-026, ADR-027): one binary behind a reverse proxy. It answers
//! HTTP/1.1 and HTTP/2 on a TCP port and HTTP/3 on the UDP port with the same number, with a
//! certificate that it makes itself, and keeps its data encrypted on the disk.

pub mod accounts;
pub mod admin;
pub mod attach;
pub mod app;
pub mod client;
pub mod config;
pub mod fetch;
pub mod connections;
pub mod keys;
pub mod mcp;
pub mod oauth;
pub mod pdf;
pub mod serve;
pub mod share;
pub mod store;
pub mod sync;
pub mod tls;
pub mod totp;
pub mod versions;
pub mod web;
pub mod welcome;

/// An error of the server, with a text for the operator.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("configuration: {0}")]
    Config(String),
    #[error("key: {0}")]
    Key(String),
    #[error("store: {0}")]
    Store(String),
    #[error("certificate: {0}")]
    Tls(String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("database: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("notes: {0}")]
    Core(#[from] chaoz_core::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
