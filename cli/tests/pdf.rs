//! F095: chaoz export --pdf writes a note as a PDF.
use std::process::Command;

#[test]
fn export_pdf_writes_a_pdf_of_a_note() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("s.db");
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_chaoz")).arg("--store").arg(&db).args(args).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8(out.stdout).unwrap()
    };
    let id = run(&["add", "Plan #trip\n\n## Day 1\n\nVienna"]).trim().to_string();
    let file = dir.path().join("plan.pdf");
    run(&["export", &id, "--pdf", file.to_str().unwrap()]);
    assert!(std::fs::read(&file).unwrap().starts_with(b"%PDF-"));
}
