//! chaoz: the command-line tool of chaoz (principle 7, F004).
//!
//! It opens the same store file as the app, in ~/Library/Application Support/chaoz (ADR-016). Each command
//! has output for people and, with `--json`, output for programs.

mod export;
mod mcp;

use chaoz_core::{Item, ItemId, Position, Search, SearchOptions, State, Store};
use clap::{Parser, Subcommand};
use serde_json::{Value, json};
use std::io::{IsTerminal, Read};
use std::path::PathBuf;
use std::process::ExitCode;
use std::str::FromStr;


#[derive(Parser)]
#[command(name = "chaoz", version, about = "Add, list, show, search, and export the items of chaoz.")]
struct Cli {
    /// The store file. The default is the store of the app.
    #[arg(long, global = true, env = "CHAOZ_STORE")]
    store: Option<PathBuf>,
    /// Output for programs: JSON.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Add an item. Without TEXT, the text comes from stdin.
    Add {
        text: Vec<String>,
        /// The parent. The default is the top level.
        #[arg(long = "in", value_name = "ID")]
        parent: Option<String>,
        /// Make the item an open task.
        #[arg(long)]
        task: bool,
    },
    /// List the children of an item, the top level by default.
    List {
        id: Option<String>,
        /// The N items with the most recent changes instead.
        #[arg(long, value_name = "N", conflicts_with_all = ["id", "trash"])]
        recent: Option<usize>,
        /// The items in the trash.
        #[arg(long, conflicts_with = "id")]
        trash: bool,
    },
    /// Show the text of an item.
    Show { id: String },
    /// Find the items that contain each word. The last word is a prefix.
    Search {
        #[arg(required = true)]
        query: Vec<String>,
        #[arg(long, default_value_t = 20)]
        limit: usize,
        /// Also search the trash.
        #[arg(long)]
        trash: bool,
    },
    /// Export items and their children as Markdown: to stdout, or one file for each item. With
    /// --pdf, one note as a typeset PDF (F095).
    Export {
        /// The item. The default is each top-level item.
        id: Option<String>,
        /// Write one .md file for each item into this folder.
        #[arg(long, value_name = "DIR")]
        dir: Option<PathBuf>,
        /// Write the note as a PDF to this file: A4, a table of contents, and page numbers.
        #[arg(long, value_name = "FILE", conflicts_with = "dir")]
        pdf: Option<PathBuf>,
    },
    /// Back up all notes and their attachments as one zip file, as the apps do (F079).
    Backup {
        /// The zip file to write.
        file: PathBuf,
    },
    /// Sign in to a server through the browser. Then `sync` sends and gets the notes.
    Login {
        /// The address of the server, for example notes.cyberdyne.example.
        server: String,
        /// The name of this device in the list of connections of the account.
        #[arg(long, default_value = "chaoz command-line tool")]
        device: String,
    },
    /// Sign out from the server. The notes stay on this computer unless you give --remove-notes.
    Logout {
        /// Also remove each note from the store on this computer.
        #[arg(long)]
        remove_notes: bool,
    },
    /// Send the changes of this computer to the server and get the changes of the server.
    Sync {
        /// Stay and sync again at each change on the server, until Control-C.
        #[arg(long)]
        watch: bool,
    },
    /// Give the tools of chaoz to an AI agent on this computer over MCP: over stdio, or over HTTP
    /// on 127.0.0.1.
    Mcp {
        /// Serve HTTP on 127.0.0.1 at this port, 0 for a free port, with a token that the command
        /// prints. The default is stdio.
        #[arg(long, value_name = "PORT")]
        http: Option<u16>,
        /// The agent reads, but does not change or create notes.
        #[arg(long)]
        read_only: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("chaoz: {e}");
            ExitCode::FAILURE
        }
    }
}

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn store_path(given: &Option<PathBuf>) -> Res<PathBuf> {
    if let Some(p) = given {
        return Ok(p.clone());
    }
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set; give --store")?);
    let dir = home.join("Library/Application Support/chaoz");
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join("chaoz.db"))
}

fn id(s: &str) -> Res<ItemId> {
    ItemId::from_str(s.trim()).map_err(|_| format!("incorrect item id: {s}").into())
}

/// The place of the sign-in: the file of `CHAOZ_VAULT_FILE`, else the keychain of macOS.
fn vault() -> Res<std::sync::Arc<dyn chaoz_sync::Vault>> {
    if let Some(f) = std::env::var_os("CHAOZ_VAULT_FILE") {
        return Ok(std::sync::Arc::new(chaoz_sync::FileVault(f.into())));
    }
    #[cfg(target_os = "macos")]
    return Ok(std::sync::Arc::new(chaoz_sync::vault::Keychain::new("cli")));
    #[cfg(not(target_os = "macos"))]
    Err("set CHAOZ_VAULT_FILE to a file for the sign-in".into())
}

/// The certificates of `CHAOZ_CA_FILE`, for a server with a private certificate authority.
fn tls() -> Res<chaoz_sync::Tls> {
    Ok(chaoz_sync::Tls { root_pem: std::env::var_os("CHAOZ_CA_FILE").map(std::fs::read_to_string).transpose()? })
}

fn print_report(cli: &Cli, r: &chaoz_sync::Report) {
    if cli.json {
        let ids = |v: &[ItemId]| v.iter().map(|i| i.to_string()).collect::<Vec<_>>();
        let storage = r.usage.map(|u| json!({ "used": u.used, "limit": u.limit, "room": u.room }));
        println!("{}", json!({ "sent": r.sent, "changed": ids(&r.changed), "refused": ids(&r.refused), "waiting": r.waiting, "full": r.full, "storage": storage }));
        return;
    }
    println!("sent: {}, changed: {}", r.sent, r.changed.len());
    for n in &r.refused {
        println!("refused, now read-only: {n}");
    }
    for w in &r.waiting {
        println!("waits: {w}");
    }
    if let Some(u) = r.usage {
        println!("storage: {} of {}", size_text(u.used), size_text(u.limit));
        if r.full {
            eprintln!("chaoz: the storage on the server is full. The changes stay on this device and go at a later sync.");
        } else if u.near() {
            eprintln!("chaoz: the storage on the server is nearly full: {} free.", size_text(u.room));
        }
    }
}

/// Bytes as text for people: B, KiB, MiB, or GiB.
fn size_text(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];
    let mut v = bytes as f64;
    let mut unit = 0;
    while v >= 1024.0 && unit < UNITS.len() - 1 {
        v /= 1024.0;
        unit += 1;
    }
    if unit == 0 { format!("{bytes} B") } else { format!("{v:.1} {}", UNITS[unit]) }
}

/// The commands of sync (F031).
fn run_sync(cli: &Cli, store: Store) -> Res<()> {
    use std::sync::Mutex;
    let store = Mutex::new(store);
    match &cli.command {
        Command::Login { server, device } => {
            let login = chaoz_sync::begin_login(server, device, &tls()?)?;
            eprintln!("Sign in and approve the device in the browser:\n{}", login.url);
            #[cfg(target_os = "macos")]
            let _ = std::process::Command::new("/usr/bin/open").arg(&login.url).status();
            let account = login.finish(std::time::Duration::from_secs(600))?;
            let v = vault()?;
            v.save(&account)?;
            let client = chaoz_sync::Client::new(account, v, tls()?)?;
            println!("signed in to {} as {}", client.server(), client.user());
            print_report(cli, &client.sync(&store)?);
        }
        Command::Logout { remove_notes } => {
            let client = chaoz_sync::Client::restore(vault()?, tls()?)?.ok_or("not signed in")?;
            let server = client.server().to_string();
            client.sign_out(&store, *remove_notes)?;
            println!("signed out from {server}");
        }
        Command::Sync { watch } => {
            let client = chaoz_sync::Client::restore(vault()?, tls()?)?.ok_or("not signed in: run chaoz login SERVER")?;
            print_report(cli, &client.sync(&store)?);
            if !*watch {
                return Ok(());
            }
            loop {
                let stop = std::sync::atomic::AtomicBool::new(false);
                let mut changed = false;
                // A new connection each 10 minutes, so that a broken one does not stay.
                let heard = client.listen(&stop, std::time::Duration::from_secs(600), |e| {
                    if e == chaoz_sync::Event::Alive {
                        return;
                    }
                    changed = true;
                    stop.store(true, std::sync::atomic::Ordering::Relaxed);
                });
                let failed = heard.is_err();
                if let Err(e) = heard {
                    eprintln!("chaoz: {e}");
                    std::thread::sleep(std::time::Duration::from_secs(10));
                }
                if changed || failed {
                    match client.sync(&store) {
                        Ok(r) => print_report(cli, &r),
                        Err(e) => eprintln!("chaoz: {e}"),
                    }
                }
            }
        }
        _ => unreachable!("only the commands of sync"),
    }
    Ok(())
}

fn run(cli: &Cli) -> Res<()> {
    let mut store = Store::open(store_path(&cli.store)?)?;
    if matches!(cli.command, Command::Login { .. } | Command::Logout { .. } | Command::Sync { .. }) {
        return run_sync(cli, store);
    }
    if let Command::Mcp { http, read_only } = &cli.command {
        let rights = chaoz_mcp::Rights { write: !read_only, create: !read_only };
        let backend = chaoz_mcp::LocalBackend::new(std::sync::Arc::new(std::sync::Mutex::new(store)), rights);
        return match http {
            Some(port) => mcp::http(std::sync::Arc::new(backend), *port),
            None => mcp::stdio(&backend),
        };
    }
    let s = &mut store;
    match &cli.command {
        Command::Add { text, parent, task } => {
            let text = if text.is_empty() {
                if std::io::stdin().is_terminal() {
                    return Err("give the text, or send it to stdin".into());
                }
                let mut t = String::new();
                std::io::stdin().read_to_string(&mut t)?;
                t.strip_suffix('\n').map(str::to_string).unwrap_or(t)
            } else {
                text.join(" ")
            };
            let parent = parent.as_deref().map(id).transpose()?.unwrap_or(ItemId::ROOT);
            let new = s.batch(|s| {
                let new = s.create(Position::LastIn(parent), &text)?;
                if *task {
                    s.set_state(new, State::Open)?;
                }
                Ok(new)
            })?;
            if cli.json {
                println!("{}", json!({ "id": new.to_string() }));
            } else {
                println!("{new}");
            }
        }
        Command::List { id: of, recent, trash } => {
            let ids = match (recent, trash) {
                (Some(n), _) => s.recent(*n)?,
                (None, true) => s.children(ItemId::TRASH)?,
                (None, false) => s.children(of.as_deref().map(id).transpose()?.unwrap_or(ItemId::ROOT))?,
            };
            let items: Vec<Item> = ids.into_iter().map(|i| s.get(i)).collect::<Result<_, _>>()?;
            if cli.json {
                let v: Vec<Value> = items.iter().map(|it| item_json(s, it, false)).collect::<Res<_>>()?;
                println!("{}", Value::Array(v));
            } else {
                for it in &items {
                    println!("{}  {}{}", it.id, mark(it.state), title(&it.text));
                }
            }
        }
        Command::Show { id: of } => {
            let it = s.get(id(of)?)?;
            if cli.json {
                println!("{}", item_json(s, &it, true)?);
            } else {
                print!("{}", it.text);
                if !it.text.ends_with('\n') {
                    println!();
                }
            }
        }
        Command::Search { query, limit, trash } => {
            let opts = SearchOptions { limit: *limit, include_trash: *trash, ..Default::default() };
            let hits = s.search(&query.join(" "), opts)?;
            if cli.json {
                let v: Vec<Value> = hits
                    .iter()
                    .map(|h| {
                        json!({ "id": h.item.to_string(), "position": h.position, "length": h.length,
                                "snippet": h.snippet })
                    })
                    .collect();
                println!("{}", Value::Array(v));
            } else {
                for h in &hits {
                    println!("{}  {}", h.item, h.snippet);
                }
            }
        }
        Command::Login { .. } | Command::Logout { .. } | Command::Sync { .. } | Command::Mcp { .. } => unreachable!("handled before"),
        Command::Backup { file } => {
            let mut out = std::io::BufWriter::new(std::fs::File::create(file)?);
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
            let b = s.backup(&mut out, now, &mut |h| s.attachment_bytes(h))?;
            if cli.json {
                println!("{}", json!({ "path": file.to_string_lossy(), "notes": b.notes, "attachments": b.attachments, "missing": b.missing, "bytes": b.bytes }));
            } else {
                println!("{}: {} notes, {} attachments, {} bytes", file.display(), b.notes, b.attachments, b.bytes);
                if b.missing > 0 {
                    println!("{} attachments are not on this device and are not in the backup", b.missing);
                }
            }
        }
        Command::Export { id: of, pdf: Some(file), .. } => {
            let Some(i) = of else { return Err("--pdf needs the id of a note".into()) };
            let note = id(i)?;
            let note = s.note_of(note)?.unwrap_or(note);
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis() as u64;
            let bytes = chaoz_pdf::note_pdf(s, note, &mut |h| s.attachment_bytes(h).ok().flatten(), now)?;
            std::fs::write(file, &bytes)?;
            if cli.json {
                println!("{}", json!({ "id": note.to_string(), "path": file.to_string_lossy(), "bytes": bytes.len() }));
            } else {
                println!("{}", file.display());
            }
        }
        Command::Export { id: of, dir, .. } => {
            let roots = match of {
                Some(i) => vec![id(i)?],
                None => s.children(ItemId::ROOT)?,
            };
            let mut out = Vec::new();
            for (n, r) in roots.into_iter().enumerate() {
                let md = export::markdown(s, r)?;
                if let Some(d) = dir {
                    std::fs::create_dir_all(d)?;
                    let path = d.join(export::file_name(&s.get(r)?.text, r));
                    let md = export::copy_attachments(s, &md, d)?;
                    std::fs::write(&path, &md)?;
                    out.push(json!({ "id": r.to_string(), "path": path.to_string_lossy() }));
                    if !cli.json {
                        println!("{}", path.display());
                    }
                } else if cli.json {
                    out.push(json!({ "id": r.to_string(), "markdown": md }));
                } else {
                    // A blank line goes between two items.
                    if n > 0 {
                        println!();
                    }
                    print!("{md}");
                }
            }
            if cli.json {
                println!("{}", Value::Array(out));
            }
        }
    }
    Ok(())
}

fn item_json(s: &Store, it: &Item, text: bool) -> Res<Value> {
    let mut v = json!({
        "id": it.id.to_string(),
        "parent": it.parent.map(|p| p.to_string()),
        "title": title(&it.text),
        "state": match it.state { State::None => "none", State::Open => "open", State::Done => "done" },
        "created_ms": it.created_ms,
        "changed_ms": it.changed_ms,
        "children": s.children(it.id)?.len(),
    });
    if text {
        v["text"] = it.text.clone().into();
        v["in_trash"] = s.in_trash(it.id)?.into();
    }
    Ok(v)
}

fn mark(state: State) -> &'static str {
    match state {
        State::None => "",
        State::Open => "[ ] ",
        State::Done => "[x] ",
    }
}

/// The first line with text, without Markdown heading marks, at most 80 characters.
pub(crate) fn title(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let line = line.trim_start_matches('#').trim();
    let mut t: String = line.chars().take(80).collect();
    if line.chars().count() > 80 {
        t.push('…');
    }
    t
}
