//! The configuration of the server: a TOML file, then the environment, which wins.

use crate::keys::MasterKey;
use crate::{Error, Result};
use ipnet::IpNet;
use serde::Deserialize;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};

/// The settings of one server.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// The address of the TCP and the UDP listener. The port is the same for both.
    pub listen: SocketAddr,
    /// The directory of the database, the attachments, and the certificate.
    pub data_dir: PathBuf,
    /// The address that clients and agents use, at the reverse proxy.
    pub public_url: String,
    /// The addresses of the reverse proxies. Only from these the server reads the Forwarded and
    /// X-Forwarded-For headers. Empty: the server reads them from no one.
    #[serde(deserialize_with = "nets")]
    pub trusted_proxies: Vec<IpNet>,
    /// The file with the master key, outside the data directory.
    pub master_key_file: Option<PathBuf>,
    /// The names in the self-signed certificate. The proxy must connect with one of them.
    pub cert_names: Vec<String>,
    /// A certificate and a key from files, in PEM form, in place of the self-signed one.
    pub cert_file: Option<PathBuf>,
    pub key_file: Option<PathBuf>,
    pub limits: Limits,
    /// Who can make an account (ADR-028). The administrator can change it on /admin, and that
    /// choice wins (ADR-033).
    pub registration: Registration,
    /// The networks that can open /admin. Empty: each address (ADR-033).
    #[serde(deserialize_with = "nets")]
    pub admin_allow: Vec<IpNet>,
    /// Seconds between two signs of life on the live channel, so that a proxy keeps it open.
    pub live_heartbeat_seconds: u64,
    /// The days that the connection log keeps (F063). 0: no connection log.
    pub connection_log_days: u32,
}

/// Who can make an account.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Registration {
    /// Each visitor.
    Open,
    /// Each person with an invite of the operator.
    Invite,
    /// No one.
    Closed,
}

impl Registration {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "open" => Some(Registration::Open),
            "invite" => Some(Registration::Invite),
            "closed" => Some(Registration::Closed),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Registration::Open => "open",
            Registration::Invite => "invite",
            Registration::Closed => "closed",
        }
    }
}

/// The limits for each client address and for each account.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    /// The largest request body, in bytes.
    pub body_bytes: usize,
    /// The requests of one address in one minute. 0 means no limit.
    pub requests_per_minute: u32,
    /// The largest batch of one note, in bytes. A batch also obeys `body_bytes`.
    pub batch_bytes: usize,
    /// The notes of one account.
    pub notes_per_account: u64,
    /// The bytes of the notes and attachments of one account, if the administrator set no
    /// other limit for the account. A batch or an attachment that passes it gets a refusal.
    pub store_bytes: u64,
    /// The bytes of the notes and attachments of all accounts together. 0 means no limit. Set it
    /// below the size of the volume of the data directory: the volume itself has no limit (F042).
    pub total_bytes: u64,
    /// The stores of users that stay open at one time.
    pub open_stores: usize,
    /// The largest attachment, in bytes.
    pub attachment_bytes: u64,
    /// The largest part of an attachment in one request, in bytes.
    pub part_bytes: usize,
    /// The days that the server keeps each version of a note. After that it keeps the last
    /// version of each day (F034).
    pub version_days: u64,
    /// The seconds with no edit after which a run of edits of one author becomes a version.
    pub version_pause_seconds: u64,
    /// The requests of one address to /admin in one minute. 0 means no limit (ADR-033).
    pub admin_requests_per_minute: u32,
    /// Wrong admin sign-ins from one address, each less than 15 minutes after the one before,
    /// that lock the address out of /admin. 0 means no lockout.
    pub admin_failures: u32,
    /// The seconds that a locked-out address cannot open /admin.
    pub admin_lockout_seconds: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            body_bytes: 32 * 1024 * 1024,
            requests_per_minute: 600,
            batch_bytes: 16 * 1024 * 1024,
            notes_per_account: 100_000,
            store_bytes: 1 << 30,
            total_bytes: 0,
            open_stores: 64,
            attachment_bytes: 256 * 1024 * 1024,
            part_bytes: 8 * 1024 * 1024,
            version_days: 30,
            version_pause_seconds: 300,
            admin_requests_per_minute: 60,
            admin_failures: 5,
            admin_lockout_seconds: 3600,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            listen: "0.0.0.0:8443".parse().expect("a valid address"),
            data_dir: PathBuf::from("data"),
            public_url: "https://localhost:8443".into(),
            trusted_proxies: Vec::new(),
            admin_allow: Vec::new(),
            master_key_file: None,
            cert_names: vec!["chaoz-server".into(), "localhost".into()],
            cert_file: None,
            key_file: None,
            limits: Limits::default(),
            registration: Registration::Invite,
            live_heartbeat_seconds: 15,
            connection_log_days: 90,
        }
    }
}

impl Config {
    /// Reads the file, if there is one, then the variables `CHAOZ_SERVER_*` of the environment.
    pub fn load(file: Option<&Path>) -> Result<Self> {
        let mut c = match file {
            Some(path) => {
                let text = std::fs::read_to_string(path)
                    .map_err(|e| Error::Config(format!("cannot read {}: {e}", path.display())))?;
                toml::from_str(&text).map_err(|e| Error::Config(format!("{}: {e}", path.display())))?
            }
            None => Config::default(),
        };
        c.apply_env(|name| std::env::var(name).ok())?;
        Ok(c)
    }

    /// Applies the environment. `get` gives the value of a variable.
    pub fn apply_env(&mut self, get: impl Fn(&str) -> Option<String>) -> Result<()> {
        fn bad(name: &str, e: impl std::fmt::Display) -> Error {
            Error::Config(format!("{name}: {e}"))
        }
        if let Some(v) = get("CHAOZ_SERVER_LISTEN") {
            self.listen = v.parse().map_err(|e| bad("CHAOZ_SERVER_LISTEN", e))?;
        }
        if let Some(v) = get("CHAOZ_SERVER_DATA_DIR") {
            self.data_dir = v.into();
        }
        if let Some(v) = get("CHAOZ_SERVER_PUBLIC_URL") {
            self.public_url = v;
        }
        if let Some(v) = get("CHAOZ_SERVER_TRUSTED_PROXIES") {
            self.trusted_proxies = list(&v).map(|s| parse_net(s)).collect::<Result<_>>()?;
        }
        if let Some(v) = get("CHAOZ_SERVER_ADMIN_ALLOW") {
            self.admin_allow = list(&v).map(|s| parse_net(s)).collect::<Result<_>>()?;
        }
        if let Some(v) = get("CHAOZ_SERVER_MASTER_KEY_FILE") {
            self.master_key_file = Some(v.into());
        }
        if let Some(v) = get("CHAOZ_SERVER_CERT_NAMES") {
            self.cert_names = list(&v).map(String::from).collect();
        }
        if let Some(v) = get("CHAOZ_SERVER_CERT_FILE") {
            self.cert_file = Some(v.into());
        }
        if let Some(v) = get("CHAOZ_SERVER_KEY_FILE") {
            self.key_file = Some(v.into());
        }
        if let Some(v) = get("CHAOZ_SERVER_BODY_BYTES") {
            self.limits.body_bytes = v.parse().map_err(|e| bad("CHAOZ_SERVER_BODY_BYTES", e))?;
        }
        if let Some(v) = get("CHAOZ_SERVER_REQUESTS_PER_MINUTE") {
            self.limits.requests_per_minute = v.parse().map_err(|e| bad("CHAOZ_SERVER_REQUESTS_PER_MINUTE", e))?;
        }
        if let Some(v) = get("CHAOZ_SERVER_BATCH_BYTES") {
            self.limits.batch_bytes = v.parse().map_err(|e| bad("CHAOZ_SERVER_BATCH_BYTES", e))?;
        }
        if let Some(v) = get("CHAOZ_SERVER_NOTES_PER_ACCOUNT") {
            self.limits.notes_per_account = v.parse().map_err(|e| bad("CHAOZ_SERVER_NOTES_PER_ACCOUNT", e))?;
        }
        if let Some(v) = get("CHAOZ_SERVER_STORE_BYTES") {
            self.limits.store_bytes = v.parse().map_err(|e| bad("CHAOZ_SERVER_STORE_BYTES", e))?;
        }
        if let Some(v) = get("CHAOZ_SERVER_TOTAL_BYTES") {
            self.limits.total_bytes = v.parse().map_err(|e| bad("CHAOZ_SERVER_TOTAL_BYTES", e))?;
        }
        if let Some(v) = get("CHAOZ_SERVER_OPEN_STORES") {
            self.limits.open_stores = v.parse().map_err(|e| bad("CHAOZ_SERVER_OPEN_STORES", e))?;
        }
        if let Some(v) = get("CHAOZ_SERVER_ATTACHMENT_BYTES") {
            self.limits.attachment_bytes = v.parse().map_err(|e| bad("CHAOZ_SERVER_ATTACHMENT_BYTES", e))?;
        }
        if let Some(v) = get("CHAOZ_SERVER_VERSION_DAYS") {
            self.limits.version_days = v.parse().map_err(|e| bad("CHAOZ_SERVER_VERSION_DAYS", e))?;
        }
        if let Some(v) = get("CHAOZ_SERVER_VERSION_PAUSE_SECONDS") {
            self.limits.version_pause_seconds = v.parse().map_err(|e| bad("CHAOZ_SERVER_VERSION_PAUSE_SECONDS", e))?;
        }
        if let Some(v) = get("CHAOZ_SERVER_CONNECTION_LOG_DAYS") {
            self.connection_log_days = v.parse().map_err(|e| bad("CHAOZ_SERVER_CONNECTION_LOG_DAYS", e))?;
        }
        if let Some(v) = get("CHAOZ_SERVER_REGISTRATION") {
            self.registration = Registration::parse(&v).ok_or_else(|| bad("CHAOZ_SERVER_REGISTRATION", "must be open, invite, or closed"))?;
        }
        if let Some(v) = get("CHAOZ_SERVER_ADMIN_REQUESTS_PER_MINUTE") {
            self.limits.admin_requests_per_minute = v.parse().map_err(|e| bad("CHAOZ_SERVER_ADMIN_REQUESTS_PER_MINUTE", e))?;
        }
        if let Some(v) = get("CHAOZ_SERVER_ADMIN_FAILURES") {
            self.limits.admin_failures = v.parse().map_err(|e| bad("CHAOZ_SERVER_ADMIN_FAILURES", e))?;
        }
        if let Some(v) = get("CHAOZ_SERVER_ADMIN_LOCKOUT_SECONDS") {
            self.limits.admin_lockout_seconds = v.parse().map_err(|e| bad("CHAOZ_SERVER_ADMIN_LOCKOUT_SECONDS", e))?;
        }
        if self.cert_file.is_some() != self.key_file.is_some() {
            return Err(Error::Config("cert_file and key_file must come together".into()));
        }
        if self.cert_names.is_empty() {
            return Err(Error::Config("cert_names must have one name or more".into()));
        }
        Ok(())
    }

    /// The master key: the variable `CHAOZ_SERVER_MASTER_KEY`, else the master key file. The
    /// file must not be in the data directory, so that a copy of the data has no key (ADR-027).
    pub fn master_key(&self) -> Result<MasterKey> {
        if let Ok(v) = std::env::var("CHAOZ_SERVER_MASTER_KEY") {
            return MasterKey::from_hex(&v);
        }
        let Some(file) = &self.master_key_file else {
            return Err(Error::Key(
                "no master key: set CHAOZ_SERVER_MASTER_KEY or master_key_file. `chaoz-server key new` makes a key".into(),
            ));
        };
        if let (Ok(f), Ok(d)) = (file.canonicalize(), self.data_dir.canonicalize()) {
            if f.starts_with(&d) {
                return Err(Error::Key(format!("the master key file {} is in the data directory", file.display())));
            }
        }
        MasterKey::from_file(file)
    }

    /// True if the server reads the forwarded headers of a request from this address.
    pub fn trusts(&self, addr: IpAddr) -> bool {
        let addr = canonical(addr);
        self.trusted_proxies.iter().any(|n| n.contains(&addr))
    }
}

/// An IPv4 address in IPv6 form is the IPv4 address.
pub fn canonical(addr: IpAddr) -> IpAddr {
    match addr {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(addr),
        v4 => v4,
    }
}

fn list(v: &str) -> impl Iterator<Item = &str> {
    v.split(',').map(str::trim).filter(|s| !s.is_empty())
}

fn nets<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Vec<IpNet>, D::Error> {
    let texts = Vec::<String>::deserialize(d)?;
    texts.iter().map(|s| parse_net(s).map_err(serde::de::Error::custom)).collect()
}

/// A network such as 10.0.0.0/8, or one address.
fn parse_net(s: &str) -> Result<IpNet> {
    s.parse::<IpNet>()
        .or_else(|_| s.parse::<IpAddr>().map(IpNet::from))
        .map_err(|_| Error::Config(format!("trusted proxy {s:?} is not an address or a network")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_environment_wins_over_the_file() {
        let mut c: Config = toml::from_str("listen = \"127.0.0.1:9000\"\ntrusted_proxies = [\"10.0.0.0/8\"]\n[limits]\nrequests_per_minute = 5\n").unwrap();
        assert_eq!(c.listen.port(), 9000);
        assert!(c.trusts("10.1.2.3".parse().unwrap()));
        assert!(!c.trusts("192.0.2.1".parse().unwrap()));
        c.apply_env(|n| match n {
            "CHAOZ_SERVER_LISTEN" => Some("127.0.0.1:9100".into()),
            "CHAOZ_SERVER_TRUSTED_PROXIES" => Some("192.0.2.1, 2001:db8::/32".into()),
            _ => None,
        })
        .unwrap();
        assert_eq!(c.listen.port(), 9100);
        assert!(c.trusts("192.0.2.1".parse().unwrap()));
        assert!(c.trusts("::ffff:192.0.2.1".parse().unwrap()), "an IPv4 address in IPv6 form");
        assert!(!c.trusts("10.1.2.3".parse().unwrap()));
        assert_eq!(c.limits.requests_per_minute, 5);
        assert!(toml::from_str::<Config>("unknown = 1").is_err());
        assert_eq!(Config::default().registration, Registration::Invite, "no open registration by default");
        assert_eq!(toml::from_str::<Config>("registration = \"open\"").unwrap().registration, Registration::Open);
        assert!(Config::default().trusted_proxies.is_empty(), "no proxy is trusted by default");
    }
}
