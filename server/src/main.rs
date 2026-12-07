//! chaoz-server: the server of chaoz and the tool of its operator.

use chaoz_server::config::Config;
use chaoz_server::keys::MasterKey;
use chaoz_server::store::Store;
use chaoz_server::{Error, Result, serve, sync, tls, web};
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "chaoz-server", version, about = "The server of chaoz: sync, sharing, and MCP endpoints.")]
struct Cli {
    /// The configuration file (TOML). The variables CHAOZ_SERVER_* of the environment win.
    #[arg(long, global = true, env = "CHAOZ_SERVER_CONFIG")]
    config: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Run the server. This is the default.
    Serve,
    /// The master key.
    Key {
        #[command(subcommand)]
        command: KeyCommand,
    },
    /// The self-signed certificate.
    Cert {
        #[command(subcommand)]
        command: CertCommand,
    },
    /// Write a consistent copy of the data and of the store of each user to an empty directory. Stop the server first, or
    /// run it against the same data directory only when the server is idle.
    Backup { dir: PathBuf },
    /// Invites for new accounts.
    Invite {
        #[command(subcommand)]
        command: InviteCommand,
    },
    /// The accounts of the users.
    Account {
        #[command(subcommand)]
        command: AccountCommand,
    },
    /// The admin account of the pages on /admin.
    Admin {
        #[command(subcommand)]
        command: AdminCommand,
    },
    /// Print the newest entries of the audit log.
    Audit {
        #[arg(long, default_value_t = 50)]
        limit: u32,
    },
    /// Print the connection log: from where and how often each user, device, and agent connects.
    Connections {
        /// Only the rows of this user.
        #[arg(long)]
        user: Option<String>,
        /// The days of the log, with today.
        #[arg(long, default_value_t = 7)]
        days: i64,
    },
}

#[derive(Subcommand)]
enum KeyCommand {
    /// Print a new random master key.
    New,
    /// Encrypt the data and the store of each user with the key of a new file. Stop the server first.
    Rotate {
        /// The file with the new master key.
        #[arg(long)]
        new_key_file: PathBuf,
    },
}

#[derive(Subcommand)]
enum InviteCommand {
    /// Print a link that makes one account.
    New {
        /// The days that the link is valid.
        #[arg(long, default_value_t = web::DEFAULT_INVITE_DAYS)]
        days: u32,
    },
}

#[derive(Subcommand)]
enum AccountCommand {
    /// Print the accounts.
    List,
    /// Lock an account: it has no session and gets no token.
    Lock { name: String },
    /// Open a locked account.
    Unlock { name: String },
    /// Remove the password, the authenticator app, the passkeys, and the recovery codes of an
    /// account, and print a link that sets a new way to sign in.
    Reset {
        name: String,
        /// The days that the link is valid.
        #[arg(long, default_value_t = web::DEFAULT_INVITE_DAYS)]
        days: u32,
    },
    /// Delete an account with its notes, its connections, and its store. This cannot be undone.
    Delete {
        name: String,
        /// Confirm the deletion.
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
enum AdminCommand {
    /// Print a new one-time password of the admin account, remove its authenticator app, and
    /// end its sessions. The next sign-in on /admin sets a new password and TOTP.
    Reset,
}

#[derive(Subcommand)]
enum CertCommand {
    /// Print the path and the fingerprint of the certificate.
    Show,
    /// Make a new self-signed certificate. Stop the server first, and give the new certificate
    /// to the proxy.
    New,
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(cli) {
        eprintln!("chaoz-server: {e}");
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<()> {
    if let Some(Command::Key { command: KeyCommand::New }) = &cli.command {
        println!("{}", MasterKey::generate()?.to_hex());
        return Ok(());
    }
    let config = Config::load(cli.config.as_deref())?;
    let master = config.master_key()?;
    match cli.command.unwrap_or(Command::Serve) {
        Command::Serve => {
            let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
            runtime.block_on(serve_until_signal(config, &master))
        }
        Command::Key { command: KeyCommand::New } => unreachable!("handled before the configuration"),
        Command::Key { command: KeyCommand::Rotate { new_key_file } } => {
            let new = MasterKey::from_file(&new_key_file)?;
            let store = Store::open(&config.data_dir, &master)?;
            // The stores of the users first, then the certificate, then the database. If a step
            // fails, the steps before it get the old key again.
            let users = sync::rekey_all(&config.data_dir, &master, &new)?;
            if let Err(e) = tls::reseal(&config.data_dir, &master, &new) {
                sync::rekey_all(&config.data_dir, &new, &master)?;
                return Err(e);
            }
            if let Err(e) = store.rekey(&new) {
                tls::reseal(&config.data_dir, &new, &master)?;
                sync::rekey_all(&config.data_dir, &new, &master)?;
                return Err(e);
            }
            println!("stores of users: {users}");
            Store::open(&config.data_dir, &new)?.audit("server", "", "master_key_rotated", "")?;
            println!("The data uses the new key. Start the server with {}.", new_key_file.display());
            Ok(())
        }
        Command::Cert { command } => {
            if config.cert_file.is_some() {
                return Err(Error::Tls("the certificate comes from cert_file: the server did not make it".into()));
            }
            if matches!(command, CertCommand::New) {
                tls::create(&config, &master)?;
                Store::open(&config.data_dir, &master)?.audit("server", "", "certificate_created", "")?;
            }
            let identity = tls::load_or_create(&config, &master)?;
            println!("certificate: {}", identity.cert_path.display());
            println!("sha256 fingerprint: {}", identity.fingerprint());
            Ok(())
        }
        Command::Backup { dir } => {
            Store::open(&config.data_dir, &master)?.backup(&dir)?;
            let users = sync::backup_all(&config.data_dir, &dir, &master)?;
            println!("backup: {} (stores of users: {users})", dir.display());
            Ok(())
        }
        Command::Invite { command: InviteCommand::New { days } } => {
            let store = Store::open(&config.data_dir, &master)?;
            let code = store.new_invite(None, days)?;
            store.audit("server", "", "invite_made", "")?;
            println!("{}", web::invite_link(&origin(&config)?, &code));
            Ok(())
        }
        Command::Account { command } => {
            let store = Store::open(&config.data_dir, &master)?;
            let unknown = |name: &str| Error::Store(format!("no account has the name {name}"));
            match command {
                AccountCommand::List => {
                    for u in store.users()? {
                        println!("{}\t{}", u.name, if u.locked { "locked" } else { "active" });
                    }
                }
                AccountCommand::Lock { name } => {
                    if !store.set_locked(&name, true)? {
                        return Err(unknown(&name));
                    }
                    store.audit(&name, "", "account_locked", "by the operator")?;
                    println!("{name} is locked.");
                }
                AccountCommand::Unlock { name } => {
                    if !store.set_locked(&name, false)? {
                        return Err(unknown(&name));
                    }
                    store.audit(&name, "", "account_unlocked", "by the operator")?;
                    println!("{name} is active.");
                }
                AccountCommand::Delete { name, yes } => {
                    if !yes {
                        return Err(Error::Store(format!("this deletes {name} and all notes of {name}: add --yes")));
                    }
                    let id = store.delete_user(&name)?.ok_or_else(|| unknown(&name))?;
                    sync::delete_store_files(&config.data_dir, &id)?;
                    store.audit(&name, "", "account_deleted", "by the operator")?;
                    println!("{name} is deleted.");
                }
                AccountCommand::Reset { name, days } => {
                    let code = store.reset_signin(&name, days)?.ok_or_else(|| unknown(&name))?;
                    store.audit(&name, "", "sign_in_reset", "by the operator")?;
                    println!("{}", web::invite_link(&origin(&config)?, &code));
                }
            }
            Ok(())
        }
        Command::Admin { command: AdminCommand::Reset } => {
            let store = Store::open(&config.data_dir, &master)?;
            let password = store.reset_admin()?;
            store.audit("admin", "", "admin_reset", "by the operator")?;
            println!("admin one-time password: {password}");
            println!("Sign in at {}/admin, then set a new password and the authenticator app.", origin(&config)?);
            Ok(())
        }
        Command::Audit { limit } => {
            for e in Store::open(&config.data_dir, &master)?.audit_log(limit)? {
                println!("{}\t{}\t{}\t{}\t{}", e.at_ms, e.actor, e.addr, e.action, e.detail);
            }
            Ok(())
        }
        Command::Connections { user, days } => {
            let rows = Store::open(&config.data_dir, &master)?.connections(days, user.as_deref(), None, 10_000)?;
            println!("day\tuser\tkind\tname\thow\taddress\tconnects\trequests\tfirst_ms\tlast_ms");
            for c in rows {
                let day = chaoz_server::connections::day_text(c.day);
                println!("{day}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", c.user, c.kind, c.name, c.how, c.addr, c.connects, c.requests, c.first_ms, c.last_ms);
            }
            Ok(())
        }
    }
}

/// The origin of the public address, for a link that the operator sends to a user.
fn origin(config: &Config) -> Result<String> {
    url::Url::parse(&config.public_url)
        .map(|u| u.origin().ascii_serialization())
        .map_err(|e| Error::Config(format!("public_url {:?}: {e}", config.public_url)))
}

async fn serve_until_signal(config: Config, master: &MasterKey) -> Result<()> {
    let public_url = config.public_url.clone();
    let proxies = config.trusted_proxies.len();
    let running = serve::start(config, master).await?;
    println!("listening: {} (TCP: HTTP/1.1, HTTP/2; UDP: HTTP/3)", running.addr);
    println!("public address: {public_url}");
    println!("certificate: {}{}", running.cert_path.display(), if running.self_signed { " (self-signed)" } else { "" });
    println!("sha256 fingerprint: {}", running.fingerprint);
    println!("registration: {}", running.state.registration()?.as_str());
    if let Some(password) = &running.admin_password {
        // The only copy of the password: the store keeps its hash (ADR-033).
        println!("admin account created. One-time password, shown only now: {password}");
        println!("Sign in at {public_url}/admin now, then set a new password and the authenticator app.");
    }
    if proxies == 0 {
        println!("no trusted proxy: the server ignores the Forwarded and X-Forwarded-For headers");
    }
    wait_for_signal().await;
    running.stop().await;
    Ok(())
}

async fn wait_for_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
