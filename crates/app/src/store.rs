use std::{path::PathBuf, sync::Mutex, time::Duration};

use belka_crypto::{Error, Pins};
use belka_protocol::{Instances, Network, Peer};
use directories::ProjectDirs;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub endpoint: String,
    pub network: Network,
    pub proxy: String,
    pub ca: PathBuf,
    pub ca_sha256: Option<String>,
    pub theme: u8,
    pub square: bool,
    pub mute: bool,
    pub autoplay: bool,
    pub language: String,
    pub remember: bool,
    pub network_chosen: bool,
    pub last_clear: Option<String>,
    pub last_ygg: Option<String>,
    pub output_device: String,
    pub microphone: String,
    pub camera: String,
    pub screen_audio: String,
    pub noise_suppression: bool,
    pub push_to_talk: bool,
    pub notification_sound: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            endpoint: belka_protocol::CLEARNET.into(),
            network: Network::Clear,
            proxy: String::new(),
            ca: PathBuf::new(),
            ca_sha256: None,
            theme: 0,
            square: false,
            mute: false,
            autoplay: true,
            language: String::new(),
            remember: true,
            network_chosen: false,
            last_clear: None,
            last_ygg: None,
            output_device: String::new(),
            microphone: String::new(),
            camera: String::new(),
            screen_audio: String::new(),
            noise_suppression: true,
            push_to_talk: false,
            notification_sound: true,
        }
    }
}

impl Settings {
    pub fn last_good(&self, network: Network) -> Option<&str> {
        match network {
            Network::Clear => self.last_clear.as_deref(),
            Network::Ygg => self.last_ygg.as_deref(),
        }
    }

    pub fn record_good(&mut self) {
        self.network_chosen = true;
        let last = match self.network {
            Network::Clear => &mut self.last_clear,
            Network::Ygg => &mut self.last_ygg,
        };
        *last = Some(self.endpoint.clone());
    }
}

static VAULT: Mutex<()> = Mutex::new(());

fn session_slot(network: Network, origin: &str, user: &str) -> Option<keyring::Entry> {
    let slot = format!(
        "{}:{:x}",
        instance_key(network, origin),
        Sha256::digest(user.as_bytes())
    );
    keyring::Entry::new("Belka Desktop Sessions", &slot).ok()
}

fn device_slot(network: Network, origin: &str) -> Option<keyring::Entry> {
    keyring::Entry::new(
        "Belka Desktop Device Sessions",
        &instance_key(network, origin),
    )
    .ok()
}

#[cfg(not(target_os = "macos"))]
pub fn device_session(network: Network, origin: &str) -> Option<belka_api::SavedSession> {
    let _guard = VAULT.lock().ok()?;
    read_slot(&device_slot(network, origin)?)
}

#[cfg(not(target_os = "macos"))]
pub fn forget_device_session(network: Network, origin: &str, active: Option<&belka_api::Api>) {
    let Ok(_guard) = VAULT.lock() else { return };
    if let Some(entry) = device_slot(network, origin) {
        if active
            .is_none_or(|api| read_slot(&entry).is_some_and(|saved| api.matches_session(&saved)))
        {
            let _ = entry.delete_credential();
        }
    }
}

// On macOS ad-hoc builds can trigger repeated Keychain authorization prompts.
// Keep the opt-in saved session in a user-private file instead; never read the
// old Keychain automatically. A user upgrading from it signs in once again.
#[cfg(target_os = "macos")]
fn mac_session_path(network: Network, origin: &str) -> Option<PathBuf> {
    Some(directory()?.join("sessions").join(format!("{:x}.json", Sha256::digest(instance_key(network, origin).as_bytes()))))
}

#[cfg(target_os = "macos")]
pub fn device_session(network: Network, origin: &str) -> Option<belka_api::SavedSession> {
    let _guard = VAULT.lock().ok()?;
    let data = Zeroizing::new(std::fs::read(mac_session_path(network, origin)?).ok()?);
    serde_json::from_slice(&data).ok()
}

#[cfg(target_os = "macos")]
pub fn store_device_session(network: Network, origin: &str, saved: &belka_api::SavedSession) -> Option<()> {
    let _guard = VAULT.lock().ok()?;
    let path = mac_session_path(network, origin)?;
    let data = Zeroizing::new(serde_json::to_vec(saved).ok()?);
    write_private(&path, &data).ok()
}

#[cfg(target_os = "macos")]
pub fn forget_device_session(network: Network, origin: &str, active: Option<&belka_api::Api>) {
    let Ok(_guard) = VAULT.lock() else { return };
    let Some(path) = mac_session_path(network, origin) else { return };
    if let Some(api) = active {
        let saved = std::fs::read(&path).ok().and_then(|bytes| {
            let bytes = Zeroizing::new(bytes);
            serde_json::from_slice(&bytes).ok()
        });
        if !saved.as_ref().is_some_and(|saved| api.matches_session(saved)) { return; }
    }
    let _ = std::fs::remove_file(path);
}

#[cfg(target_os = "macos")]
pub fn write_private(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    use std::{io::Write, os::unix::fs::{OpenOptionsExt, PermissionsExt}};
    let dir = path.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    std::fs::create_dir_all(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
    let result = file.write_all(data).and_then(|()| file.sync_all()).and_then(|()| std::fs::rename(&tmp, path));
    if result.is_err() { let _ = std::fs::remove_file(&tmp); }
    result
}

fn read_slot(entry: &keyring::Entry) -> Option<belka_api::SavedSession> {
    let data = Zeroizing::new(entry.get_secret().ok()?);
    serde_json::from_slice(&data).ok()
}

#[cfg(not(target_os = "macos"))]
pub fn stored_session(
    network: Network,
    origin: &str,
    user: &str,
) -> Option<belka_api::SavedSession> {
    let _guard = VAULT.lock().ok()?;
    read_slot(&session_slot(network, origin, user)?)
}

#[cfg(target_os = "macos")]
pub fn stored_session(network: Network, origin: &str, user: &str) -> Option<belka_api::SavedSession> {
    device_session(network, origin).filter(|saved| saved.username() == user)
}

#[cfg(not(target_os = "macos"))]
pub fn store_device_session(
    network: Network,
    origin: &str,
    saved: &belka_api::SavedSession,
) -> Option<()> {
    let _guard = VAULT.lock().ok()?;
    let data = Zeroizing::new(serde_json::to_vec(saved).ok()?);
    device_slot(network, origin)?.set_secret(&data).ok()
}

#[cfg(not(target_os = "macos"))]
pub fn forget_session(network: Network, origin: &str, user: &str, active: Option<&belka_api::Api>) {
    let Ok(_guard) = VAULT.lock() else {
        return;
    };
    let Some(entry) = session_slot(network, origin, user) else {
        return;
    };
    if active.is_none_or(|api| read_slot(&entry).is_some_and(|saved| api.matches_session(&saved))) {
        let _ = entry.delete_credential();
    }
}

#[cfg(target_os = "macos")]
pub fn forget_session(network: Network, origin: &str, user: &str, active: Option<&belka_api::Api>) {
    if stored_session(network, origin, user).is_some() {
        forget_device_session(network, origin, active);
    }
}

pub fn directory() -> Option<PathBuf> {
    ProjectDirs::from("", "", "Belka").map(|dirs| dirs.data_dir().to_owned())
}

pub struct Store(Mutex<Connection>);

impl Store {
    pub fn open() -> rusqlite::Result<Self> {
        let connection = match directory().filter(|path| std::fs::create_dir_all(path).is_ok()) {
            Some(path) => {
                let db_path = path.join("desktop.sqlite3");
                let connection = Connection::open(&db_path)?;
                // Settings, identity pins and cached routing data are private
                // to the OS user; keep them unreadable by other local accounts.
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700));
                    let _ = std::fs::set_permissions(&db_path, std::fs::Permissions::from_mode(0o600));
                }
                connection
            }
            None => Connection::open_in_memory()?,
        };
        connection.busy_timeout(Duration::from_secs(3))?;
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS settings (id INTEGER PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS identity_pins (
                instance TEXT NOT NULL, local TEXT NOT NULL, remote_id INTEGER NOT NULL,
                remote TEXT NOT NULL, public_key TEXT NOT NULL,
                PRIMARY KEY (instance, local, remote_id)
             );
             CREATE TABLE IF NOT EXISTS instance_lists (kind TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS connection_routes (instance TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS restore_sessions (instance TEXT PRIMARY KEY);
             DROP TABLE IF EXISTS routes;
             DROP TABLE IF EXISTS pins;",
        )?;
        Ok(Self(Mutex::new(connection)))
    }

    pub fn settings(&self) -> Option<Settings> {
        let row: String = self
            .0
            .lock()
            .ok()?
            .query_row("SELECT value FROM settings WHERE id=1", [], |row| {
                row.get(0)
            })
            .ok()?;
        serde_json::from_str(&row).ok()
    }

    pub fn save(&self, settings: &Settings) -> Option<()> {
        let mut preferences = settings.clone();
        preferences.ca.clear();
        preferences.ca_sha256 = None;
        preferences.proxy.clear();
        self.0
            .lock()
            .ok()?
            .execute(
                "INSERT OR REPLACE INTO settings VALUES (1, ?1)",
                [serde_json::to_string(&preferences).ok()?],
            )
            .ok()?;
        Some(())
    }

    pub fn instance_list(&self, kind: &str) -> Instances {
        self.0
            .lock()
            .ok()
            .and_then(|db| {
                let data: String = db
                    .query_row(
                        "SELECT value FROM instance_lists WHERE kind=?1",
                        [kind],
                        |row| row.get(0),
                    )
                    .ok()?;
                serde_json::from_str(&data).ok()
            })
            .unwrap_or_default()
    }

    pub fn save_instance_list(&self, kind: &str, list: &Instances) -> Option<()> {
        self.0
            .lock()
            .ok()?
            .execute(
                "INSERT OR REPLACE INTO instance_lists VALUES (?1, ?2)",
                params![kind, serde_json::to_string(list).ok()?],
            )
            .ok()?;
        Some(())
    }

    pub fn restoration_allowed(&self, network: Network, origin: &str) -> bool {
        self.0.lock().is_ok_and(|db| {
            db.query_row(
                "SELECT 1 FROM restore_sessions WHERE instance=?1",
                [instance_key(network, origin)],
                |_| Ok(()),
            )
            .is_ok()
        })
    }

    pub fn allow_restoration(&self, network: Network, origin: &str, allow: bool) -> Option<()> {
        let query = if allow {
            "INSERT OR IGNORE INTO restore_sessions VALUES (?1)"
        } else {
            "DELETE FROM restore_sessions WHERE instance=?1"
        };
        self.0
            .lock()
            .ok()?
            .execute(query, [instance_key(network, origin)])
            .ok()?;
        Some(())
    }
}

fn instance_key(network: Network, origin: &str) -> String {
    let url = url::Url::parse(origin.trim())
        .map_or_else(|_| origin.trim().to_owned(), |url| url.to_string());
    format!("{network:?}:{:x}", Sha256::digest(url.as_bytes()))
}

pub struct InstancePins {
    pub store: std::sync::Arc<Store>,
    instance: String,
}

impl InstancePins {
    pub fn new(store: std::sync::Arc<Store>, network: Network, origin: &str) -> Self {
        Self {
            store,
            instance: instance_key(network, origin),
        }
    }
}

impl Pins for InstancePins {
    fn verify(&self, local: &str, peer: &Peer) -> Result<bool, Error> {
        let mut db = self.store.0.lock().map_err(|_| Error::PinStore)?;
        let transaction = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|_| Error::PinStore)?;
        transaction
            .execute(
                "INSERT OR IGNORE INTO identity_pins VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    self.instance,
                    local,
                    peer.user_id,
                    peer.username,
                    peer.crypto_public_key
                ],
            )
            .map_err(|_| Error::PinStore)?;
        let (remote, key) = transaction
            .query_row(
                "SELECT remote, public_key FROM identity_pins WHERE instance=?1 AND local=?2 AND remote_id=?3",
                params![self.instance, local, peer.user_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .map_err(|_| Error::PinStore)?;
        transaction.commit().map_err(|_| Error::PinStore)?;
        Ok(remote == peer.username && key == peer.crypto_public_key)
    }

    fn reset(&self, local: &str, peer: &Peer) -> Result<(), Error> {
        let mut db = self.store.0.lock().map_err(|_| Error::PinStore)?;
        let transaction = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|_| Error::PinStore)?;
        transaction
            .execute(
                "DELETE FROM identity_pins WHERE instance=?1 AND local=?2 AND remote_id=?3",
                params![self.instance, local, peer.user_id],
            )
            .map_err(|_| Error::PinStore)?;
        transaction
            .execute(
                "INSERT INTO identity_pins VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    self.instance,
                    local,
                    peer.user_id,
                    peer.username,
                    peer.crypto_public_key
                ],
            )
            .map_err(|_| Error::PinStore)?;
        transaction.commit().map_err(|_| Error::PinStore)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory_store() -> std::sync::Arc<Store> {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE identity_pins (
                    instance TEXT NOT NULL, local TEXT NOT NULL, remote_id INTEGER NOT NULL,
                    remote TEXT NOT NULL, public_key TEXT NOT NULL,
                    PRIMARY KEY (instance, local, remote_id)
                 );",
            )
            .unwrap();
        std::sync::Arc::new(Store(Mutex::new(connection)))
    }

    #[test]
    fn pins_are_keyed_by_user_id_and_support_explicit_reset() {
        let pins = InstancePins::new(memory_store(), Network::Clear, "https://belka.example");
        let peer = Peer {
            user_id: 42,
            username: "alice".into(),
            crypto_public_key: "key-one".into(),
            avatar_emoji: String::new(),
        };
        assert!(pins.verify("me", &peer).unwrap());
        let changed = Peer {
            user_id: 42,
            username: "alice-renamed".into(),
            crypto_public_key: "key-two".into(),
            avatar_emoji: String::new(),
        };
        assert!(!pins.verify("me", &changed).unwrap());
        pins.reset("me", &changed).unwrap();
        assert!(pins.verify("me", &changed).unwrap());
        let other = Peer {
            user_id: 43,
            username: "alice-renamed".into(),
            crypto_public_key: "key-three".into(),
            avatar_emoji: String::new(),
        };
        assert!(pins.verify("me", &other).unwrap());
    }

    #[test]
    fn default_settings_match_web_and_android_defaults() {
        let settings = Settings::default();
        assert!(settings.autoplay);
        assert!(!settings.square);
        assert_eq!(settings.theme, 0);
        assert!(settings.noise_suppression);
        assert!(!settings.push_to_talk);
        assert!(settings.notification_sound);
    }
}
