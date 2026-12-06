//! The compact binary form of a batch and of a personal batch for the wire (F038).
//!
//! - The form starts with the bytes `CZ`, a kind (`N` for a note batch, `P` for a personal
//!   batch, `V` for the content of a version), and the version of the form. A reader refuses a version that it does not know.
//! - A number is an unsigned LEB128 varint. An id is 16 bytes. A text or a byte string is its
//!   length, then its bytes. An optional id is the byte 0, or the byte 1 and the id.
//! - A reader checks each length against the bytes that are left before it reserves memory, so
//!   that a short, damaged batch cannot ask for much memory.

use crate::hlc::Stamp;
use crate::notes::{Flag, PersonalBatch, PersonalOp, PersonalValue};
use crate::{Batch, Error, ItemId, MoveOp, Result, State, StateOp, TextOp};

/// The version of the form that this core writes and reads.
pub const WIRE_VERSION: u8 = 1;

const NOTE: u8 = b'N';
const PERSONAL: u8 = b'P';
const VERSION: u8 = b'V';
/// The smallest encoded size of a move, a state, a text, and a personal write, in bytes.
const MIN_MOVE: usize = 2 + 16 + 16 + 1 + 1 + 1;
const MIN_STATE: usize = 16 + 1 + 2;
const MIN_TEXT: usize = 16 + 1;
const MIN_PERSONAL: usize = 16 + 1 + 1 + 2;
const MIN_ITEM: usize = 16 + 16 + 1 + 1 + 1;

#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn num(&mut self, mut v: u64) {
        while v >= 0x80 {
            self.0.push((v as u8) | 0x80);
            v >>= 7;
        }
        self.0.push(v as u8);
    }
    fn id(&mut self, id: ItemId) {
        self.0.extend_from_slice(&id.0);
    }
    fn opt_id(&mut self, id: Option<ItemId>) {
        match id {
            Some(id) => {
                self.0.push(1);
                self.id(id);
            }
            None => self.0.push(0),
        }
    }
    fn bytes(&mut self, b: &[u8]) {
        self.num(b.len() as u64);
        self.0.extend_from_slice(b);
    }
    fn stamp(&mut self, s: Stamp) {
        self.num(s.ts);
        self.num(s.dev);
    }
    fn head(&mut self, kind: u8) {
        self.0.extend_from_slice(&[b'C', b'Z', kind, WIRE_VERSION]);
    }
}

struct Reader<'a> {
    b: &'a [u8],
}

impl<'a> Reader<'a> {
    fn open(b: &'a [u8], kind: u8, limit: usize) -> Result<Self> {
        if b.len() > limit {
            return Err(Error::TooLarge { size: b.len(), limit });
        }
        match b {
            [b'C', b'Z', k, v, rest @ ..] if *k == kind && *v == WIRE_VERSION => Ok(Reader { b: rest }),
            [b'C', b'Z', k, _, ..] if *k == kind => Err(Error::Wire("an unknown version of the form")),
            _ => Err(Error::Wire("not a batch of this kind")),
        }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if n > self.b.len() {
            return Err(Error::Wire("the batch ends too early"));
        }
        let (head, rest) = self.b.split_at(n);
        self.b = rest;
        Ok(head)
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn num(&mut self) -> Result<u64> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let b = self.byte()?;
            let part = u64::from(b & 0x7f);
            if shift == 63 && part > 1 {
                return Err(Error::Wire("a number is too large"));
            }
            v |= part << shift;
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err(Error::Wire("a number is too large"))
    }
    fn id(&mut self) -> Result<ItemId> {
        Ok(ItemId(self.take(16)?.try_into().expect("16 bytes")))
    }
    fn opt_id(&mut self) -> Result<Option<ItemId>> {
        match self.byte()? {
            0 => Ok(None),
            1 => Ok(Some(self.id()?)),
            _ => Err(Error::Wire("an optional id has a wrong mark")),
        }
    }
    fn bytes(&mut self) -> Result<&'a [u8]> {
        let n = self.num()?;
        self.take(usize::try_from(n).map_err(|_| Error::Wire("a length is too large"))?)
    }
    fn text(&mut self) -> Result<String> {
        String::from_utf8(self.bytes()?.to_vec()).map_err(|_| Error::Wire("a text is not UTF-8"))
    }
    fn stamp(&mut self) -> Result<Stamp> {
        Ok(Stamp { ts: self.num()?, dev: self.num()? })
    }
    /// The number of entries of a list, if each entry has at least `min` bytes.
    fn count(&mut self, min: usize) -> Result<usize> {
        let n = self.num()?;
        if n > (self.b.len() / min) as u64 {
            return Err(Error::Wire("a list is longer than the batch"));
        }
        Ok(n as usize)
    }
    fn end(&self) -> Result<()> {
        if self.b.is_empty() { Ok(()) } else { Err(Error::Wire("bytes after the end of the batch")) }
    }
}

impl Batch {
    /// The batch in the binary form of the wire.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.head(NOTE);
        w.id(self.note);
        w.num(self.since);
        w.num(self.version);
        w.num(self.moves.len() as u64);
        for m in &self.moves {
            w.stamp(m.stamp);
            w.id(m.item);
            w.id(m.parent);
            w.bytes(m.key.as_bytes());
            w.opt_id(m.from);
            w.opt_id(m.to);
        }
        w.num(self.states.len() as u64);
        for s in &self.states {
            w.id(s.item);
            w.0.push(s.state as u8);
            w.stamp(s.stamp);
        }
        w.num(self.texts.len() as u64);
        for t in &self.texts {
            w.id(t.item);
            w.bytes(&t.updates);
        }
        w.0
    }

    /// Reads a batch in the binary form of the wire. A batch of more than `limit` bytes, a damaged
    /// batch, and a batch of an unknown version give an error.
    pub fn decode(bytes: &[u8], limit: usize) -> Result<Batch> {
        let mut r = Reader::open(bytes, NOTE, limit)?;
        let note = r.id()?;
        let since = r.num()?;
        let version = r.num()?;
        let mut moves = Vec::with_capacity(r.count(MIN_MOVE)?);
        for _ in 0..moves.capacity() {
            let stamp = r.stamp()?;
            let item = r.id()?;
            let parent = r.id()?;
            let key = r.text()?;
            moves.push(MoveOp { stamp, item, parent, key, from: r.opt_id()?, to: r.opt_id()? });
        }
        let mut states = Vec::with_capacity(r.count(MIN_STATE)?);
        for _ in 0..states.capacity() {
            let item = r.id()?;
            let state = match r.byte()? {
                0 => State::None,
                1 => State::Open,
                2 => State::Done,
                _ => return Err(Error::Wire("an unknown task state")),
            };
            states.push(StateOp { item, state, stamp: r.stamp()? });
        }
        let mut texts = Vec::with_capacity(r.count(MIN_TEXT)?);
        for _ in 0..texts.capacity() {
            let item = r.id()?;
            texts.push(TextOp { item, updates: r.bytes()?.to_vec() });
        }
        r.end()?;
        Ok(Batch { note, since, version, moves, states, texts })
    }
}

impl PersonalBatch {
    /// The personal batch in the binary form of the wire.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.head(PERSONAL);
        w.num(self.since);
        w.num(self.version);
        w.num(self.ops.len() as u64);
        for op in &self.ops {
            w.id(op.note);
            match &op.value {
                PersonalValue::Flag(flag, on) => {
                    w.0.push(*flag as u8);
                    w.0.push(u8::from(*on));
                }
                PersonalValue::Place(key) => {
                    w.0.push(2);
                    w.bytes(key.as_bytes());
                }
            }
            w.stamp(op.stamp);
        }
        w.0
    }

    /// Reads a personal batch in the binary form of the wire, as `Batch::decode` does.
    pub fn decode(bytes: &[u8], limit: usize) -> Result<PersonalBatch> {
        let mut r = Reader::open(bytes, PERSONAL, limit)?;
        let since = r.num()?;
        let version = r.num()?;
        let mut ops = Vec::with_capacity(r.count(MIN_PERSONAL)?);
        for _ in 0..ops.capacity() {
            let note = r.id()?;
            let value = match r.byte()? {
                k @ (0 | 1) => {
                    let flag = if k == Flag::Archived as u8 { Flag::Archived } else { Flag::Pinned };
                    match r.byte()? {
                        0 => PersonalValue::Flag(flag, false),
                        1 => PersonalValue::Flag(flag, true),
                        _ => return Err(Error::Wire("a flag is not 0 or 1")),
                    }
                }
                2 => PersonalValue::Place(r.text()?),
                _ => return Err(Error::Wire("an unknown kind of personal data")),
            };
            ops.push(PersonalOp { note, value, stamp: r.stamp()? });
        }
        r.end()?;
        Ok(PersonalBatch { since, version, ops })
    }
}

impl crate::NoteContent {
    /// The content of a version in the binary form, kind `V`.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.head(VERSION);
        w.id(self.note);
        w.num(self.items.len() as u64);
        for i in &self.items {
            w.id(i.id);
            w.id(i.parent);
            w.bytes(i.key.as_bytes());
            w.bytes(i.text.as_bytes());
            w.0.push(i.state as u8);
        }
        w.0
    }

    /// Reads a content in the binary form. `limit` is the largest size that the caller takes.
    pub fn decode(bytes: &[u8], limit: usize) -> Result<crate::NoteContent> {
        let mut r = Reader::open(bytes, VERSION, limit)?;
        let note = r.id()?;
        let n = r.count(MIN_ITEM)?;
        let mut items = Vec::with_capacity(n);
        for _ in 0..n {
            items.push(crate::VersionItem {
                id: r.id()?,
                parent: r.id()?,
                key: r.text()?,
                text: r.text()?,
                state: match r.byte()? {
                    0 => State::None,
                    1 => State::Open,
                    2 => State::Done,
                    _ => return Err(Error::Wire("an unknown task state")),
                },
            });
        }
        r.end()?;
        Ok(crate::NoteContent { note, items })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: usize = 1 << 20;

    fn sample() -> Batch {
        let note = ItemId::new();
        let item = ItemId::new();
        let stamp = Stamp { ts: (1_765_000_000_000 << 16) | 7, dev: u64::MAX >> 1 };
        Batch {
            note,
            since: 3,
            version: 300,
            moves: vec![
                MoveOp { stamp, item: note, parent: ItemId::ROOT, key: "a0".into(), from: None, to: Some(note) },
                MoveOp { stamp, item, parent: note, key: "zz~ü".into(), from: Some(ItemId::new()), to: Some(note) },
            ],
            states: vec![StateOp { item, state: State::Done, stamp }],
            texts: vec![TextOp { item, updates: vec![0, 1, 2, 255] }, TextOp { item: note, updates: Vec::new() }],
        }
    }

    fn personal() -> PersonalBatch {
        let stamp = Stamp { ts: 1 << 40, dev: 9 };
        let note = ItemId::new();
        PersonalBatch {
            since: 0,
            version: u64::MAX,
            ops: vec![
                PersonalOp { note, value: PersonalValue::Flag(Flag::Pinned, true), stamp },
                PersonalOp { note, value: PersonalValue::Flag(Flag::Archived, false), stamp },
                PersonalOp { note, value: PersonalValue::Place("a1".into()), stamp },
            ],
        }
    }

    #[test]
    fn a_batch_comes_back_as_it_went() {
        let b = sample();
        assert_eq!(Batch::decode(&b.encode(), LIMIT).unwrap(), b);
        let empty = Batch { note: ItemId::new(), since: 0, version: 0, moves: vec![], states: vec![], texts: vec![] };
        assert_eq!(Batch::decode(&empty.encode(), LIMIT).unwrap(), empty);
        let p = personal();
        assert_eq!(PersonalBatch::decode(&p.encode(), LIMIT).unwrap(), p);
    }

    #[test]
    fn a_damaged_batch_gives_an_error() {
        let bytes = sample().encode();
        for end in 0..bytes.len() {
            assert!(Batch::decode(&bytes[..end], LIMIT).is_err(), "cut at {end}");
        }
        let mut more = bytes.clone();
        more.push(0);
        assert!(matches!(Batch::decode(&more, LIMIT), Err(Error::Wire(_))));
        let mut version = bytes.clone();
        version[3] = WIRE_VERSION + 1;
        assert!(matches!(Batch::decode(&version, LIMIT), Err(Error::Wire("an unknown version of the form"))));
        assert!(Batch::decode(&personal().encode(), LIMIT).is_err(), "a personal batch is not a note batch");
        assert!(PersonalBatch::decode(&bytes, LIMIT).is_err());
        // The state byte of the only state op: after the moves, the count of the states, and the id.
        let mut state = bytes.clone();
        let moves_only = Batch { states: vec![], texts: vec![], ..sample() }.encode().len();
        let at = moves_only - 2 + 1 + 16;
        assert_eq!(state[at], State::Done as u8);
        state[at] = 7;
        assert!(matches!(Batch::decode(&state, LIMIT), Err(Error::Wire("an unknown task state"))));
        // A list that says it has 2^60 entries, in a batch of 40 bytes.
        let mut w = Writer::default();
        w.head(NOTE);
        w.id(ItemId::new());
        w.num(0);
        w.num(0);
        w.num(1 << 60);
        assert!(matches!(Batch::decode(&w.0, LIMIT), Err(Error::Wire("a list is longer than the batch"))));
        let mut w = Writer::default();
        w.head(PERSONAL);
        w.0.extend_from_slice(&[0xff; 11]);
        assert!(matches!(PersonalBatch::decode(&w.0, LIMIT), Err(Error::Wire("a number is too large"))));
    }

    #[test]
    fn a_too_large_batch_gives_an_error() {
        let mut b = sample();
        b.texts[0].updates = vec![7; 2000];
        let bytes = b.encode();
        assert!(matches!(Batch::decode(&bytes, 1000), Err(Error::TooLarge { limit: 1000, .. })));
        assert!(Batch::decode(&bytes, bytes.len()).is_ok());
    }
}
