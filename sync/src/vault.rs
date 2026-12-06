//! Where a device keeps its sign-in: the macOS Keychain, a file, or memory for tests.

#[cfg(not(target_family = "wasm"))]
use crate::Error;
use crate::Result;
use serde::{Deserialize, Serialize};
#[cfg(not(target_family = "wasm"))]
use std::path::PathBuf;
use std::sync::Mutex;

/// The sign-in of a device at one server. The refresh token is a secret.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// The origin of the server.
    pub server: String,
    /// The name of the account on the server.
    pub user: String,
    /// The id of this device as an OAuth client.
    pub client_id: String,
    pub refresh: String,
}

/// A place for the sign-in of a device.
pub trait Vault: Send + Sync {
    fn load(&self) -> Result<Option<Account>>;
    fn save(&self, account: &Account) -> Result<()>;
    fn delete(&self) -> Result<()>;
}

/// The sign-in in memory, for tests.
#[derive(Default)]
pub struct MemoryVault(Mutex<Option<Account>>);

impl Vault for MemoryVault {
    fn load(&self) -> Result<Option<Account>> {
        Ok(self.0.lock().unwrap_or_else(|e| e.into_inner()).clone())
    }
    fn save(&self, account: &Account) -> Result<()> {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(account.clone());
        Ok(())
    }
    fn delete(&self) -> Result<()> {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
        Ok(())
    }
}

/// The sign-in in a JSON file that only the user can read: for a system with no keychain.
#[cfg(not(target_family = "wasm"))]
pub struct FileVault(pub PathBuf);

#[cfg(not(target_family = "wasm"))]
impl Vault for FileVault {
    fn load(&self) -> Result<Option<Account>> {
        match std::fs::read(&self.0) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes).map_err(|e| Error::Vault(e.to_string()))?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    fn save(&self, account: &Account) -> Result<()> {
        if let Some(dir) = self.0.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.0.with_extension("tmp");
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
        std::io::Write::write_all(&mut opts.open(&tmp)?, &serde_json::to_vec(account).map_err(|e| Error::Vault(e.to_string()))?)?;
        std::fs::rename(&tmp, &self.0)?;
        Ok(())
    }
    fn delete(&self) -> Result<()> {
        match std::fs::remove_file(&self.0) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}

/// The sign-in as a generic password in the login keychain of macOS.
#[cfg(target_os = "macos")]
pub struct Keychain {
    pub service: String,
    pub account: String,
}

#[cfg(target_os = "macos")]
impl Keychain {
    /// The item of chaoz for one program, for example "app" or "cli".
    pub fn new(program: &str) -> Self {
        Keychain { service: "chaoz sync".into(), account: program.into() }
    }
}

#[cfg(target_os = "macos")]
impl Vault for Keychain {
    fn load(&self) -> Result<Option<Account>> {
        use security_framework::passwords::get_generic_password;
        match get_generic_password(&self.service, &self.account) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes).map_err(|e| Error::Vault(e.to_string()))?)),
            // errSecItemNotFound
            Err(e) if e.code() == -25300 => Ok(None),
            Err(e) => Err(Error::Vault(e.to_string())),
        }
    }
    fn save(&self, account: &Account) -> Result<()> {
        let bytes = serde_json::to_vec(account).map_err(|e| Error::Vault(e.to_string()))?;
        security_framework::passwords::set_generic_password(&self.service, &self.account, &bytes).map_err(|e| Error::Vault(e.to_string()))
    }
    fn delete(&self) -> Result<()> {
        match security_framework::passwords::delete_generic_password(&self.service, &self.account) {
            Err(e) if e.code() != -25300 => Err(Error::Vault(e.to_string())),
            _ => Ok(()),
        }
    }
}
