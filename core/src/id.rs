use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};
use std::fmt;
use std::str::FromStr;

/// The id of an item: 16 bytes, unique on all devices (UUID version 7).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemId(pub [u8; 16]);

impl ItemId {
    /// The root of the tree. Each visible item is below it.
    pub const ROOT: ItemId = ItemId([0; 16]);
    /// The trash. A deleted item is below it.
    pub const TRASH: ItemId = ItemId([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);

    /// A new id, ordered by the time of creation.
    pub fn new() -> Self {
        ItemId(*uuid::Uuid::now_v7().as_bytes())
    }

    /// True for the root and the trash, which never move.
    pub fn is_fixed(&self) -> bool {
        *self == Self::ROOT || *self == Self::TRASH
    }
}

impl Default for ItemId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for ItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        uuid::Uuid::from_bytes(self.0).hyphenated().fmt(f)
    }
}

impl fmt::Debug for ItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for ItemId {
    type Err = uuid::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(ItemId(*uuid::Uuid::parse_str(s)?.as_bytes()))
    }
}

impl ToSql for ItemId {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::Borrowed(ValueRef::Blob(&self.0)))
    }
}

impl FromSql for ItemId {
    fn column_result(v: ValueRef<'_>) -> FromSqlResult<Self> {
        let b = v.as_blob()?;
        let a: [u8; 16] = b.try_into().map_err(|_| FromSqlError::InvalidBlobSize { expected_size: 16, blob_size: b.len() })?;
        Ok(ItemId(a))
    }
}
