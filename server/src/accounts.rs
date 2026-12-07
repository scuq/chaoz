//! The accounts of the server (ADR-028): users, their ways to sign in, invites, the sessions of
//! the browser, and the delay after wrong tries. The admin account is one more row of `users`
//! with `admin = 1` (ADR-033). The store keeps a password as an Argon2id hash
//! and each code or token as a SHA-256 hash.

use crate::store::{Store, now_ms};
use crate::{Error, Result, keys};
use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use data_encoding::{BASE32_NOPAD, BASE64URL_NOPAD};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    admin INTEGER NOT NULL,
    locked INTEGER NOT NULL DEFAULT 0,
    password_hash TEXT,
    totp_secret BLOB,
    totp_step INTEGER NOT NULL DEFAULT 0,
    created_ms INTEGER NOT NULL,
    must_change INTEGER NOT NULL DEFAULT 0,
    store_bytes INTEGER) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS passkeys (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    data TEXT NOT NULL,
    created_ms INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS recovery_codes (
    hash TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS invites (
    hash TEXT PRIMARY KEY,
    user_id TEXT,
    expires_ms INTEGER NOT NULL,
    used_ms INTEGER) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS sessions (
    hash TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    csrf TEXT NOT NULL,
    expires_ms INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS throttle (
    key TEXT PRIMARY KEY,
    failures INTEGER NOT NULL,
    last_ms INTEGER NOT NULL,
    until_ms INTEGER NOT NULL) WITHOUT ROWID;
";

/// Changes of the tables above for a database of an older version.
pub fn migrate(db: &Connection) -> Result<()> {
    let has: bool = db.query_row("SELECT count(*) FROM pragma_table_info('users') WHERE name = 'must_change'", [], |r| r.get::<_, i64>(0))? > 0;
    if !has {
        db.execute_batch("ALTER TABLE users ADD COLUMN must_change INTEGER NOT NULL DEFAULT 0;")?;
    }
    let has: bool = db.query_row("SELECT count(*) FROM pragma_table_info('users') WHERE name = 'store_bytes'", [], |r| r.get::<_, i64>(0))? > 0;
    if !has {
        db.execute_batch("ALTER TABLE users ADD COLUMN store_bytes INTEGER;")?;
    }
    // ADR-033: the first user was the administrator. Only the admin account is now.
    db.execute("UPDATE users SET admin = 0 WHERE admin = 1 AND name != ?1", [ADMIN_NAME])?;
    Ok(())
}

/// The name of the admin account (ADR-033).
pub const ADMIN_NAME: &str = "admin";
/// The characters of the one-time password of the admin account: 26 letters and digits, with no
/// 0, 1, l, and o, which look alike.
const ADMIN_PASSWORD_CHARS: &[u8] = b"abcdefghijkmnpqrstuvwxyz23456789";
/// The length of the one-time password: 24 characters of 5 bits, 120 bits.
const ADMIN_PASSWORD_LEN: usize = 24;

/// The hours of a session of the browser.
const SESSION_HOURS: i64 = 12;
/// The recovery codes of one account.
pub const RECOVERY_CODES: usize = 10;
/// Wrong tries with no delay, for one account and for one address.
pub const ACCOUNT_FREE_TRIES: u32 = 5;
pub const ADDR_FREE_TRIES: u32 = 20;
/// The longest delay after a wrong try, in seconds.
pub const MAX_DELAY_SECONDS: i64 = 900;
/// After this time with no wrong try, the count starts again.
const THROTTLE_FORGET_MS: i64 = 24 * 3600 * 1000;

/// One account.
#[derive(Clone, Debug, PartialEq)]
pub struct User {
    /// A UUID. It is also the user handle of the passkeys.
    pub id: String,
    pub name: String,
    pub admin: bool,
    pub locked: bool,
}

/// An account with what the server needs to check a password sign-in.
pub struct Credentials {
    pub user: User,
    pub password_hash: Option<String>,
    pub totp_secret: Option<Vec<u8>>,
    pub totp_step: u64,
}

/// The way to sign in that a new account starts with.
pub enum SignIn {
    /// `totp_step` is the step of the code that proved the secret.
    Password { hash: String, totp_secret: Vec<u8>, totp_step: u64 },
    /// `id` is the credential id as text, `data` the passkey as JSON.
    Passkey { id: String, data: String },
}

/// Why the server made no account.
#[derive(Debug)]
pub enum SignupError {
    NameTaken,
    /// The invite is unknown, used, or too old.
    Invite,
    /// No invite, and the registration is not open.
    Closed,
    Other(Error),
}

impl<E: Into<Error>> From<E> for SignupError {
    fn from(e: E) -> Self {
        SignupError::Other(e.into())
    }
}

/// A session of the browser.
pub struct Session {
    pub user: User,
    /// The token that each form of the session sends back.
    pub csrf: String,
    /// The hash of the cookie, to end the session.
    pub hash: String,
}

/// A random token of 256 bits, as text for an address or a header.
pub fn token() -> Result<String> {
    Ok(BASE64URL_NOPAD.encode(&keys::random::<32>()?))
}

/// The SHA-256 hash of a token or a code, as the store keeps it.
pub fn digest(text: &str) -> String {
    hex::encode(Sha256::digest(text.as_bytes()))
}

/// The names that the audit log uses for the server itself, and the admin account. No user
/// registers them, so that no user sees the entries of the server as the activity of an account.
const RESERVED_NAMES: [&str; 3] = ["server", "unknown", ADMIN_NAME];

/// A name is 3 to 32 characters: small letters, digits, period, hyphen, underscore.
pub fn valid_name(name: &str) -> bool {
    !RESERVED_NAMES.contains(&name) && (3..=32).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}

/// The Argon2id hash of a password, with a new salt, in PHC form.
pub fn hash_password(password: &str) -> Result<String> {
    let salt: [u8; 16] = keys::random()?;
    Argon2::default()
        .hash_password_with_salt(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| Error::Store(format!("cannot hash the password: {e}")))
}

/// True if the password gives the hash.
pub fn verify_password(password: &str, hash: &str) -> bool {
    Argon2::default().verify_password(password.as_bytes(), hash).is_ok()
}

/// Does the work of a password check for an account that does not exist, so that the time of
/// the answer does not show if an account exists.
pub fn verify_no_password(password: &str) {
    static DUMMY: OnceLock<String> = OnceLock::new();
    let hash = DUMMY.get_or_init(|| hash_password("no such account").unwrap_or_default());
    let _ = verify_password(password, hash);
}

/// The seconds that a client waits after this number of wrong tries.
pub fn delay_seconds(failures: u32, free: u32) -> i64 {
    if failures < free {
        return 0;
    }
    (1i64 << (failures - free).min(20)).min(MAX_DELAY_SECONDS)
}

/// A new one-time password of the admin account, in groups of four.
fn admin_password() -> Result<String> {
    let bytes = keys::random::<ADMIN_PASSWORD_LEN>()?;
    let chars: Vec<u8> = bytes.iter().map(|b| ADMIN_PASSWORD_CHARS[(*b as usize) % ADMIN_PASSWORD_CHARS.len()]).collect();
    Ok(chars.chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join("-"))
}

fn recovery_code() -> Result<String> {
    let text = BASE32_NOPAD.encode(&keys::random::<10>()?).to_ascii_lowercase();
    Ok(text.as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join("-"))
}

/// A recovery code as the store hashes it: with no hyphens, no spaces, in small letters.
fn normal_code(code: &str) -> String {
    code.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase()
}

fn user_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<User> {
    Ok(User { id: r.get(0)?, name: r.get(1)?, admin: r.get(2)?, locked: r.get(3)? })
}

fn user_by(db: &Connection, column: &str, value: &str) -> rusqlite::Result<Option<User>> {
    db.query_row(&format!("SELECT id, name, admin, locked FROM users WHERE {column} = ?1"), [value], user_row).optional()
}

/// Makes new recovery codes for an account. The old codes go.
fn new_codes(db: &Connection, user_id: &str) -> Result<Vec<String>> {
    db.execute("DELETE FROM recovery_codes WHERE user_id = ?1", [user_id])?;
    let mut codes = Vec::with_capacity(RECOVERY_CODES);
    for _ in 0..RECOVERY_CODES {
        let code = recovery_code()?;
        db.execute("INSERT INTO recovery_codes (hash, user_id) VALUES (?1, ?2)", params![digest(&normal_code(&code)), user_id])?;
        codes.push(code);
    }
    Ok(codes)
}

impl Store {
    pub fn user(&self, id: &str) -> Result<Option<User>> {
        Ok(user_by(&self.db(), "id", id)?)
    }

    pub fn user_named(&self, name: &str) -> Result<Option<User>> {
        Ok(user_by(&self.db(), "name", name)?)
    }

    /// All accounts of users, in the order of their names. The admin account is not one.
    pub fn users(&self) -> Result<Vec<User>> {
        let db = self.db();
        let mut q = db.prepare("SELECT id, name, admin, locked FROM users WHERE admin = 0 ORDER BY name")?;
        let rows = q.query_map([], user_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The account with this name, with its password hash and its TOTP secret.
    pub fn credentials(&self, name: &str) -> Result<Option<Credentials>> {
        Ok(self
            .db()
            .query_row(
                "SELECT id, name, admin, locked, password_hash, totp_secret, totp_step FROM users WHERE name = ?1",
                [name],
                |r| Ok(Credentials { user: user_row(r)?, password_hash: r.get(4)?, totp_secret: r.get(5)?, totp_step: r.get::<_, i64>(6)?.max(0) as u64 }),
            )
            .optional()?)
    }

    /// Makes an invite and gives its code. With `user_id`, the invite gives an account that is
    /// there a new way to sign in. Else it makes one new account.
    pub fn new_invite(&self, user_id: Option<&str>, days: u32) -> Result<String> {
        let code = token()?;
        let expires = now_ms() + i64::from(days) * 24 * 3600 * 1000;
        self.db().execute("INSERT INTO invites (hash, user_id, expires_ms) VALUES (?1, ?2, ?3)", params![digest(&code), user_id, expires])?;
        Ok(code)
    }

    /// None: the invite is not valid. Some(None): it makes a new account. Some(Some(user)): it
    /// gives this account a new way to sign in.
    pub fn invite(&self, code: &str) -> Result<Option<Option<User>>> {
        let db = self.db();
        let row: Option<Option<String>> = db
            .query_row("SELECT user_id FROM invites WHERE hash = ?1 AND used_ms IS NULL AND expires_ms > ?2", params![digest(code), now_ms()], |r| r.get(0))
            .optional()?;
        Ok(match row {
            None => None,
            Some(None) => Some(None),
            Some(Some(id)) => user_by(&db, "id", &id)?.map(Some),
        })
    }

    /// Makes an account, or with the invite of an account gives that account its way to sign in.
    /// Gives the account, its recovery codes, and true if the call made the account.
    pub fn signup(&self, id: &str, name: &str, invite: Option<&str>, open: bool, signin: &SignIn) -> std::result::Result<(User, Vec<String>, bool), SignupError> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let now = now_ms();
        let mut target = None;
        match invite {
            Some(code) => {
                let hash = digest(code);
                let row: Option<Option<String>> = tx
                    .query_row("SELECT user_id FROM invites WHERE hash = ?1 AND used_ms IS NULL AND expires_ms > ?2", params![hash, now], |r| r.get(0))
                    .optional()?;
                target = row.ok_or(SignupError::Invite)?;
                tx.execute("UPDATE invites SET used_ms = ?1 WHERE hash = ?2", params![now, hash])?;
            }
            None if !open => return Err(SignupError::Closed),
            None => {}
        }
        let created = target.is_none();
        let user = match target {
            Some(user_id) => user_by(&tx, "id", &user_id)?.filter(|u| u.id == id).ok_or(SignupError::Invite)?,
            None => {
                if user_by(&tx, "name", name)?.is_some() {
                    return Err(SignupError::NameTaken);
                }
                tx.execute("INSERT INTO users (id, name, admin, created_ms) VALUES (?1, ?2, 0, ?3)", params![id, name, now])?;
                User { id: id.into(), name: name.into(), admin: false, locked: false }
            }
        };
        match signin {
            SignIn::Password { hash, totp_secret, totp_step } => {
                tx.execute("UPDATE users SET password_hash = ?1, totp_secret = ?2, totp_step = ?3 WHERE id = ?4", params![hash, totp_secret, *totp_step as i64, user.id])?;
            }
            SignIn::Passkey { id, data } => {
                tx.execute("INSERT INTO passkeys (id, user_id, data, created_ms) VALUES (?1, ?2, ?3, ?4)", params![id, user.id, data, now])?;
            }
        }
        let codes = new_codes(&tx, &user.id)?;
        tx.commit()?;
        Ok((user, codes, created))
    }

    /// Locks or opens an account. A locked account has no session and gets no token. False if
    /// there is no such account.
    /// The storage limit that the administrator set for an account, in bytes. None: the
    /// default of the configuration.
    pub fn store_limit(&self, user_id: &str) -> Result<Option<u64>> {
        let v: Option<Option<i64>> = self.db().query_row("SELECT store_bytes FROM users WHERE id = ?1", [user_id], |r| r.get(0)).optional()?;
        Ok(v.flatten().map(|b| b.max(0) as u64))
    }

    /// Sets the storage limit of an account, or with None the default. False if no user with no
    /// admin right has the name.
    pub fn set_store_limit(&self, name: &str, bytes: Option<u64>) -> Result<bool> {
        let bytes = bytes.map(|b| i64::try_from(b).unwrap_or(i64::MAX));
        Ok(self.db().execute("UPDATE users SET store_bytes = ?1 WHERE name = ?2 AND admin = 0", params![bytes, name])? > 0)
    }

    pub fn set_locked(&self, name: &str, locked: bool) -> Result<bool> {
        let db = self.db();
        let n = db.execute("UPDATE users SET locked = ?1 WHERE name = ?2 AND admin = 0", params![locked, name])?;
        if locked && n > 0 {
            db.execute("DELETE FROM sessions WHERE user_id IN (SELECT id FROM users WHERE name = ?1 AND admin = 0)", [name])?;
        }
        Ok(n > 0)
    }

    /// Removes each way to sign in of an account, and its sessions, and gives the code of an
    /// invite for a new way. None if there is no such account.
    pub fn reset_signin(&self, name: &str, days: u32) -> Result<Option<String>> {
        let user = {
            let db = self.db();
            let Some(user) = user_by(&db, "name", name)?.filter(|u| !u.admin) else { return Ok(None) };
            db.execute("UPDATE users SET password_hash = NULL, totp_secret = NULL, totp_step = 0 WHERE id = ?1", [&user.id])?;
            for table in ["passkeys", "recovery_codes", "sessions"] {
                db.execute(&format!("DELETE FROM {table} WHERE user_id = ?1"), [&user.id])?;
            }
            db.execute("DELETE FROM invites WHERE user_id = ?1", [&user.id])?;
            user
        };
        self.new_invite(Some(&user.id), days).map(Some)
    }

    /// Keeps the step of a TOTP code, so that the code works one time only.
    pub fn set_totp_step(&self, user_id: &str, step: u64) -> Result<()> {
        self.db().execute("UPDATE users SET totp_step = ?1 WHERE id = ?2", params![step as i64, user_id])?;
        Ok(())
    }

    /// True if the code is a recovery code of the account. The code is gone then.
    pub fn use_recovery_code(&self, user_id: &str, code: &str) -> Result<bool> {
        let n = self.db().execute("DELETE FROM recovery_codes WHERE hash = ?1 AND user_id = ?2", params![digest(&normal_code(code)), user_id])?;
        Ok(n > 0)
    }

    /// New recovery codes for an account. The old codes go.
    pub fn new_recovery_codes(&self, user_id: &str) -> Result<Vec<String>> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let codes = new_codes(&tx, user_id)?;
        tx.commit()?;
        Ok(codes)
    }

    /// Adds a passkey to an account. An id that is there already gives an error.
    pub fn add_passkey(&self, user_id: &str, id: &str, data: &str) -> Result<()> {
        self.db().execute("INSERT INTO passkeys (id, user_id, data, created_ms) VALUES (?1, ?2, ?3, ?4)", params![id, user_id, data, now_ms()])?;
        Ok(())
    }

    /// The passkeys of an account: the id, the time, and the data.
    pub fn passkeys(&self, user_id: &str) -> Result<Vec<(String, i64, String)>> {
        let db = self.db();
        let mut q = db.prepare("SELECT id, created_ms, data FROM passkeys WHERE user_id = ?1 ORDER BY created_ms")?;
        let rows = q.query_map([user_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The owner and the data of one passkey.
    pub fn passkey(&self, id: &str) -> Result<Option<(User, String)>> {
        let db = self.db();
        let row: Option<(String, String)> = db.query_row("SELECT user_id, data FROM passkeys WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let Some((user_id, data)) = row else { return Ok(None) };
        Ok(user_by(&db, "id", &user_id)?.map(|u| (u, data)))
    }

    pub fn update_passkey(&self, id: &str, data: &str) -> Result<()> {
        self.db().execute("UPDATE passkeys SET data = ?1 WHERE id = ?2", params![data, id])?;
        Ok(())
    }

    /// Removes a passkey. The last way to sign in of an account stays: false then.
    pub fn delete_passkey(&self, user_id: &str, id: &str) -> Result<bool> {
        let db = self.db();
        let others: i64 = db.query_row(
            "SELECT (SELECT count(*) FROM passkeys WHERE user_id = ?1 AND id != ?2) + (SELECT count(*) FROM users WHERE id = ?1 AND password_hash IS NOT NULL)",
            params![user_id, id],
            |r| r.get(0),
        )?;
        if others == 0 {
            return Ok(false);
        }
        Ok(db.execute("DELETE FROM passkeys WHERE id = ?1 AND user_id = ?2", params![id, user_id])? > 0)
    }

    /// Starts a session of the browser and gives the value of its cookie.
    pub fn new_session(&self, user_id: &str) -> Result<String> {
        self.new_session_for(user_id, SESSION_HOURS * 3600 * 1000)
    }

    /// Starts a session that ends after `ms` milliseconds.
    pub fn new_session_for(&self, user_id: &str, ms: i64) -> Result<String> {
        let (cookie, csrf) = (token()?, token()?);
        let now = now_ms();
        let db = self.db();
        db.execute("DELETE FROM sessions WHERE expires_ms < ?1", [now])?;
        db.execute(
            "INSERT INTO sessions (hash, user_id, csrf, expires_ms) VALUES (?1, ?2, ?3, ?4)",
            params![digest(&cookie), user_id, csrf, now + ms],
        )?;
        Ok(cookie)
    }

    /// The session of a user cookie, if it is not too old and the account is not locked. A
    /// session of the admin account is never a user session (ADR-033).
    pub fn session(&self, cookie: &str) -> Result<Option<Session>> {
        self.session_of(cookie, false)
    }

    /// The session of an admin cookie. A user session is never an admin session.
    pub fn admin_session(&self, cookie: &str) -> Result<Option<Session>> {
        self.session_of(cookie, true)
    }

    fn session_of(&self, cookie: &str, admin: bool) -> Result<Option<Session>> {
        let hash = digest(cookie);
        Ok(self
            .db()
            .query_row(
                "SELECT u.id, u.name, u.admin, u.locked, s.csrf FROM sessions s JOIN users u ON u.id = s.user_id
                 WHERE s.hash = ?1 AND s.expires_ms > ?2 AND u.locked = 0 AND u.admin = ?3",
                params![hash, now_ms(), admin],
                |r| Ok(Session { user: user_row(r)?, csrf: r.get(4)?, hash: hash.clone() }),
            )
            .optional()?)
    }

    pub fn end_session(&self, hash: &str) -> Result<()> {
        self.db().execute("DELETE FROM sessions WHERE hash = ?1", [hash])?;
        Ok(())
    }

    /// The seconds that this key must wait before its next try. 0: no wait.
    pub fn throttle_wait(&self, key: &str, now: i64) -> Result<i64> {
        let until: Option<i64> = self.db().query_row("SELECT until_ms FROM throttle WHERE key = ?1", [key], |r| r.get(0)).optional()?;
        Ok(until.map(|u| (u - now + 999).div_euclid(1000).max(0)).unwrap_or(0))
    }

    /// Counts a wrong try of this key and sets its delay. The delay grows with each try.
    pub fn throttle_fail(&self, key: &str, free: u32, now: i64) -> Result<()> {
        let db = self.db();
        let row: Option<(u32, i64)> = db.query_row("SELECT failures, last_ms FROM throttle WHERE key = ?1", [key], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let failures = match row {
            Some((n, last)) if now - last < THROTTLE_FORGET_MS => n.saturating_add(1),
            _ => 1,
        };
        db.execute("DELETE FROM throttle WHERE last_ms < ?1", [now - THROTTLE_FORGET_MS])?;
        db.execute(
            "INSERT INTO throttle (key, failures, last_ms, until_ms) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (key) DO UPDATE SET failures = ?2, last_ms = ?3, until_ms = ?4",
            params![key, failures, now, now + delay_seconds(failures, free) * 1000],
        )?;
        Ok(())
    }

    pub fn throttle_clear(&self, key: &str) -> Result<()> {
        self.db().execute("DELETE FROM throttle WHERE key = ?1", [key])?;
        Ok(())
    }

    /// Counts a wrong try of this key for a lockout: after `max` wrong tries, each less than
    /// `window_ms` after the one before, the key waits `lock_ms`. True if this try locked it.
    pub fn lockout_fail(&self, key: &str, max: u32, window_ms: i64, lock_ms: i64, now: i64) -> Result<bool> {
        let db = self.db();
        let row: Option<(u32, i64)> = db.query_row("SELECT failures, last_ms FROM throttle WHERE key = ?1", [key], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let failures = match row {
            Some((n, last)) if now - last < window_ms => n.saturating_add(1),
            _ => 1,
        };
        let locked = max > 0 && failures >= max;
        db.execute(
            "INSERT INTO throttle (key, failures, last_ms, until_ms) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (key) DO UPDATE SET failures = ?2, last_ms = ?3, until_ms = ?4",
            params![key, if locked { 0 } else { failures }, now, if locked { now + lock_ms } else { 0 }],
        )?;
        Ok(locked)
    }

    /// Makes the admin account at the first start and gives its one-time password. None if the
    /// account is there. An error if a user has the name of the admin account.
    pub fn seed_admin(&self) -> Result<Option<String>> {
        let db = self.db();
        if let Some(u) = user_by(&db, "name", ADMIN_NAME)? {
            if u.admin {
                return Ok(None);
            }
            return Err(Error::Store(format!("the user {ADMIN_NAME} is not the admin account: delete or rename it first (ADR-033)")));
        }
        drop(db);
        let password = admin_password()?;
        let hash = hash_password(&password)?;
        let id = uuid::Builder::from_random_bytes(keys::random()?).into_uuid().to_string();
        self.db().execute(
            "INSERT INTO users (id, name, admin, password_hash, created_ms, must_change) VALUES (?1, ?2, 1, ?3, ?4, 1)",
            params![id, ADMIN_NAME, hash, now_ms()],
        )?;
        Ok(Some(password))
    }

    /// The admin account with its password hash and TOTP secret, and true if it must set a new
    /// password and TOTP first.
    pub fn admin_credentials(&self) -> Result<Option<(Credentials, bool)>> {
        Ok(self
            .db()
            .query_row(
                "SELECT id, name, admin, locked, password_hash, totp_secret, totp_step, must_change FROM users WHERE admin = 1 AND name = ?1",
                [ADMIN_NAME],
                |r| {
                    Ok((
                        Credentials { user: user_row(r)?, password_hash: r.get(4)?, totp_secret: r.get(5)?, totp_step: r.get::<_, i64>(6)?.max(0) as u64 },
                        r.get::<_, bool>(7)?,
                    ))
                },
            )
            .optional()?)
    }

    /// Sets the new password and the TOTP secret of the admin account after its first sign-in.
    pub fn set_admin_signin(&self, password_hash: &str, totp_secret: &[u8], totp_step: u64) -> Result<()> {
        self.db().execute(
            "UPDATE users SET password_hash = ?1, totp_secret = ?2, totp_step = ?3, must_change = 0 WHERE admin = 1 AND name = ?4",
            params![password_hash, totp_secret, totp_step as i64, ADMIN_NAME],
        )?;
        Ok(())
    }

    /// Gives the admin account a new one-time password, removes its TOTP secret, and ends its
    /// sessions. Makes the account if it is not there.
    pub fn reset_admin(&self) -> Result<String> {
        if let Some(password) = self.seed_admin()? {
            return Ok(password);
        }
        let password = admin_password()?;
        let hash = hash_password(&password)?;
        let db = self.db();
        db.execute(
            "UPDATE users SET password_hash = ?1, totp_secret = NULL, totp_step = 0, must_change = 1, locked = 0 WHERE admin = 1 AND name = ?2",
            params![hash, ADMIN_NAME],
        )?;
        db.execute("DELETE FROM sessions WHERE user_id IN (SELECT id FROM users WHERE admin = 1)", [])?;
        Ok(password)
    }

    /// The registration that the administrator set, if any. It wins over the configuration.
    pub fn registration(&self) -> Result<Option<crate::config::Registration>> {
        let v: Option<String> = self.db().query_row("SELECT value FROM meta WHERE key = 'registration'", [], |r| r.get(0)).optional()?;
        Ok(v.and_then(|v| crate::config::Registration::parse(&v)))
    }

    pub fn set_registration(&self, r: crate::config::Registration) -> Result<()> {
        self.db().execute(
            "INSERT INTO meta (key, value) VALUES ('registration', ?1) ON CONFLICT (key) DO UPDATE SET value = ?1",
            [r.as_str()],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::MasterKey;

    fn store() -> (Store, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        (Store::open(dir.path(), &MasterKey::generate().unwrap()).unwrap(), dir)
    }

    #[test]
    fn the_delay_grows_with_each_wrong_try() {
        let (store, _dir) = store();
        let mut now = 1_000_000;
        let mut waits = Vec::new();
        for _ in 0..20 {
            store.throttle_fail("account:alice", ACCOUNT_FREE_TRIES, now).unwrap();
            let wait = store.throttle_wait("account:alice", now).unwrap();
            waits.push(wait);
            now += wait * 1000;
        }
        assert_eq!(waits[..4], [0, 0, 0, 0], "the first tries have no delay");
        assert_eq!(waits[4..10], [1, 2, 4, 8, 16, 32]);
        assert_eq!(waits[19], MAX_DELAY_SECONDS, "the delay has an upper limit");
        assert_eq!(store.throttle_wait("account:bob", now).unwrap(), 0, "each key has its own count");
        assert_eq!(store.throttle_wait("account:alice", now).unwrap(), 0, "the delay is over");
        store.throttle_fail("account:alice", ACCOUNT_FREE_TRIES, now + THROTTLE_FORGET_MS).unwrap();
        assert_eq!(store.throttle_wait("account:alice", now + THROTTLE_FORGET_MS).unwrap(), 0, "after one day the count starts again");
        store.throttle_fail("account:carol", 0, now).unwrap();
        store.throttle_clear("account:carol").unwrap();
        assert_eq!(store.throttle_wait("account:carol", now).unwrap(), 0);
    }

    #[test]
    fn the_store_keeps_no_password_and_no_code_as_text() {
        let hash = hash_password("correct horse battery").unwrap();
        assert!(hash.starts_with("$argon2id$"), "{hash}");
        assert!(verify_password("correct horse battery", &hash));
        assert!(!verify_password("correct horse", &hash));
        assert_ne!(hash, hash_password("correct horse battery").unwrap(), "each hash has its own salt");

        let (store, _dir) = store();
        let signin = SignIn::Password { hash, totp_secret: vec![1; 20], totp_step: 0 };
        let (user, codes, _) = store.signup("id-1", "alice", None, true, &signin).unwrap();
        assert!(!user.admin, "the first account is an ordinary account (ADR-033)");
        assert_eq!(codes.len(), RECOVERY_CODES);
        assert_eq!(codes[0].len(), 19, "{}", codes[0]);
        let text: Vec<String> = store.db().prepare("SELECT hash FROM recovery_codes").unwrap().query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        assert!(codes.iter().all(|c| !text.contains(c)));
        assert!(store.use_recovery_code("id-1", &codes[0].to_uppercase().replace('-', " ")).unwrap(), "the form of the code is free");
        assert!(!store.use_recovery_code("id-1", &codes[0]).unwrap(), "a recovery code works one time");
        assert!(!store.use_recovery_code("id-2", &codes[1]).unwrap(), "the code of a different account");
    }

    #[test]
    fn names_have_a_narrow_form() {
        for good in ["alice", "a.b-c_9", "abc"] {
            assert!(valid_name(good), "{good}");
        }
        for bad in ["server", "unknown", "admin", "ab", "Alice", "a b c", "alice@cyberdyne.example", "a<b>c", &"a".repeat(33)] {
            assert!(!valid_name(bad), "{bad}");
        }
    }

    #[test]
    fn the_admin_account_starts_with_a_one_time_password() {
        let (store, _dir) = store();
        let password = store.seed_admin().unwrap().expect("the first start makes the account");
        assert_eq!(password.len(), 29, "{password}");
        assert!(store.seed_admin().unwrap().is_none(), "the next start keeps the account");
        let (c, must_change) = store.admin_credentials().unwrap().unwrap();
        assert!(must_change && c.user.admin && c.totp_secret.is_none());
        assert!(verify_password(&password, c.password_hash.as_deref().unwrap()));
        assert!(!store.set_locked(ADMIN_NAME, true).unwrap(), "the account commands of users do not reach the admin");
        assert!(store.reset_signin(ADMIN_NAME, 1).unwrap().is_none());
        let cookie = store.new_session(&c.user.id).unwrap();
        assert!(store.session(&cookie).unwrap().is_none(), "an admin session is never a user session");
        assert!(store.admin_session(&cookie).unwrap().is_some());
        store.set_admin_signin("hash", &[1; 20], 7).unwrap();
        assert!(!store.admin_credentials().unwrap().unwrap().1);
        let again = store.reset_admin().unwrap();
        assert_ne!(again, password);
        assert!(store.admin_session(&cookie).unwrap().is_none(), "a reset ends the sessions");
        assert!(store.admin_credentials().unwrap().unwrap().1, "after a reset the admin sets a password and TOTP again");
    }

    #[test]
    fn an_address_is_locked_out_after_wrong_tries_in_a_short_time() {
        let (store, _dir) = store();
        let (window, lock) = (60_000, 3_600_000);
        assert!(!store.lockout_fail("admin-addr:a", 3, window, lock, 0).unwrap());
        assert!(!store.lockout_fail("admin-addr:a", 3, window, lock, 70_000).unwrap(), "after the window the count starts again");
        assert!(!store.lockout_fail("admin-addr:a", 3, window, lock, 80_000).unwrap());
        assert!(store.lockout_fail("admin-addr:a", 3, window, lock, 90_000).unwrap());
        assert_eq!(store.throttle_wait("admin-addr:a", 90_000).unwrap(), 3600);
        assert_eq!(store.throttle_wait("admin-addr:b", 90_000).unwrap(), 0);
    }
}
