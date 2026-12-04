//! chaoz: the command-line tool of chaoz (principle 7, F004).
//!
//! It opens the same store file as the app, in the App Group container (ADR-007). Each command
//! has output for people and, with `--json`, output for programs.

mod export;

use chaoz_core::{Item, ItemId, Position, Search, SearchOptions, State, Store};
use clap::{Parser, Subcommand};
use serde_json::{Value, json};
use std::io::{IsTerminal, Read};
use std::path::PathBuf;
use std::process::ExitCode;
use std::str::FromStr;

/// The App Group that the app and the tool share (ADR-007).
const APP_GROUP: &str = "group.6X9SR4MVJ7.at.73c.chaoz";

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
    /// Export items and their children as Markdown: to stdout, or one file for each item.
    Export {
        /// The item. The default is each top-level item.
        id: Option<String>,
        /// Write one .md file for each item into this folder.
        #[arg(long, value_name = "DIR")]
        dir: Option<PathBuf>,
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
    let dir = home.join("Library/Group Containers").join(APP_GROUP);
    let db = dir.join("chaoz.db");
    // macOS lets only a program with the App Group in its signature use the group container, and
    // a create of the folder can report success and make nothing. So only a store file that
    // opens for writing counts. A build with no signature uses the same fallback as the app.
    let _ = std::fs::create_dir_all(&dir);
    if std::fs::OpenOptions::new().create(true).append(true).open(&db).is_ok() {
        return Ok(db);
    }
    let dir = home.join("Library/Application Support/chaoz");
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join("chaoz.db"))
}

fn id(s: &str) -> Res<ItemId> {
    ItemId::from_str(s.trim()).map_err(|_| format!("incorrect item id: {s}").into())
}

fn run(cli: &Cli) -> Res<()> {
    let mut store = Store::open(store_path(&cli.store)?)?;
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
        Command::Export { id: of, dir } => {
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
