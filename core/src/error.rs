use crate::ItemId;

/// An error of the core.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("text merge error: {0}")]
    Text(String),
    #[error("the item {0} does not exist")]
    NotFound(ItemId),
    #[error("the move puts the item {0} inside itself")]
    Cycle(ItemId),
    #[error("the item {0} is the root or the trash and cannot change")]
    Fixed(ItemId),
    #[error("incorrect position: {0}")]
    Position(&'static str),
    #[error("a remote timestamp is {ahead_ms} ms ahead of the local clock; the limit is {limit_ms} ms")]
    ClockAhead { ahead_ms: u64, limit_ms: u64 },
    #[error("the note {0} is read-only: the server refused a change of it")]
    ReadOnly(ItemId),
    #[error("help request: {0}")]
    Request(String),
    #[error("key: {0}")]
    Key(&'static str),
    #[error("damaged batch: {0}")]
    Wire(&'static str),
    #[error("the batch has {size} bytes; the limit is {limit} bytes")]
    TooLarge { size: usize, limit: usize },
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<loro::LoroError> for Error {
    fn from(e: loro::LoroError) -> Self {
        Error::Text(e.to_string())
    }
}

impl From<loro::LoroEncodeError> for Error {
    fn from(e: loro::LoroEncodeError) -> Self {
        Error::Text(e.to_string())
    }
}
