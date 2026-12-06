//! Puts the files of the web client (ADR-034) into the binary: each file of web/app/dist, which
//! web/app/build.sh makes. With no dist the server builds with no web client and says so under
//! /app. CHAOZ_WEB_CLIENT=required makes that an error, for the build of a release.

use std::fmt::Write;
use std::path::{Path, PathBuf};

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            walk(&p, out);
        } else {
            out.push(p);
        }
    }
}

fn main() {
    println!("cargo::rustc-check-cfg=cfg(web_client)");
    println!("cargo::rerun-if-env-changed=CHAOZ_WEB_CLIENT");
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../web/app");
    let dist = app.join("dist");
    let mut code = String::from("pub static FILES: &[File] = &[\n");
    if dist.join("index.html").is_file() {
        println!("cargo::rerun-if-changed={}", dist.display());
        println!("cargo::rustc-cfg=web_client");
        let mut files = Vec::new();
        walk(&dist, &mut files);
        for f in files.iter().filter(|f| f.extension().is_none_or(|e| e != "br")) {
            let name = f.strip_prefix(&dist).unwrap().to_str().unwrap().replace('\\', "/");
            let br = PathBuf::from(format!("{}.br", f.display()));
            let br = if br.is_file() { format!("Some(include_bytes!({:?}))", br.canonicalize().unwrap()) } else { "None".to_string() };
            writeln!(code, "    File {{ path: {name:?}, bytes: include_bytes!({:?}), br: {br} }},", f.canonicalize().unwrap()).unwrap();
        }
    } else {
        if std::env::var("CHAOZ_WEB_CLIENT").is_ok_and(|v| v == "required") {
            panic!("CHAOZ_WEB_CLIENT=required, and web/app/dist has no build: run web/app/build.sh first");
        }
        // The directory changes when a build makes dist.
        if app.is_dir() {
            println!("cargo::rerun-if-changed={}", app.display());
        }
    }
    code.push_str("];\n");
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("web_client.rs"), code).unwrap();
}
