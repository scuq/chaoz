//! F038: a store that the core encrypts with a key (the feature sqlcipher).
#![cfg(feature = "sqlcipher")]

use chaoz_core::{Error, ItemId, Options, Position, Search, Store};

fn keyed(key: [u8; 32]) -> Options {
    Options { key: Some(key), no_checkpoint_thread: true, ..Options::default() }
}

#[test]
fn an_encrypted_store_opens_only_with_its_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("user.db");
    {
        let mut s = Store::open_with(&path, keyed([7; 32])).unwrap();
        let note = s.create(Position::LastIn(ItemId::ROOT), "Zebrafish secret").unwrap();
        s.create(Position::LastIn(note), "Item of the zebrafish").unwrap();
        assert_eq!(s.search("zebrafish", Default::default()).unwrap().len(), 2, "the index works in the encrypted file");
    }
    for entry in std::fs::read_dir(dir.path()).unwrap() {
        let bytes = std::fs::read(entry.unwrap().path()).unwrap();
        assert!(!bytes.windows(9).any(|w| w.eq_ignore_ascii_case(b"zebrafish")), "no plain text on the disk");
    }
    assert!(matches!(Store::open_with(&path, keyed([8; 32])), Err(Error::Key(_))));
    assert!(Store::open(&path).is_err(), "no key: the file is not a database");
    let s = Store::open_with(&path, keyed([7; 32])).unwrap();
    assert_eq!(s.children(ItemId::ROOT).unwrap().len(), 1);
}
