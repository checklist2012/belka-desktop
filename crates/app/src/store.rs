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
    pub noise_suppression: bool,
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
            remember: false,
            network_chosen: false,
            last_clear: None,
            last_ygg: None,
            output_device: String::new(),
            noise_suppression: true,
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

fn route_slot(instance: &str) -> Option<keyring::Entry> {
    keyring::Entry::new("Belka Desktop Routes", instance).ok()
}

fn device_slot(network: Network, origin: &str) -> Option<keyring::Entry> {
    keyring::Entry::new("Belka Desktop Device Sessions", &instance_key(network, origin)).ok()
}

pub fn device_session(network: Network, origin: &str) -> Option<belka_api::SavedSession> {
    let _guard = VAULT.lock().ok()?;
    read_slot(&device_slot(network, origin)?)
}

pub fn forget_device_session(network: Network, origin: &str, active: Option<&belka_api::Api>) {
    let Ok(_guard) = VAULT.lock() else { return };
    if let Some(entry) = device_slot(network, origin) {
        if active.is_none_or(|api| read_slot(&entry).is_some_and(|saved| api.matches_session(&saved))) {
            let _ = entry.delete_credential();
        }
    }
}

fn read_slot(entry: &keyring::Entry) -> Option<belka_api::SavedSession> {
    let data = Zeroizing::new(entry.get_secret().ok()?);
    serde_json::from_slice(&data).ok()
}

pub fn stored_session(
    network: Network,
    origin: &str,
    user: &str,
) -> Option<belka_api::SavedSession> {
    let _guard = VAULT.lock().ok()?;
    read_slot(&session_slot(network, origin, user)?)
}

pub fn store_device_session(
    network: Network,
    origin: &str,
    saved: &belka_api::SavedSession,
) -> Option<()> {
    let _guard = VAULT.lock().ok()?;
    let data = Zeroizing::new(serde_json::to_vec(saved).ok()?);
    device_slot(network, origin)?.set_secret(&data).ok()
}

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

pub fn directory() -> Option<PathBuf> {
    ProjectDirs::from("", "", "Belka").map(|dirs| dirs.data_dir().to_owned())
}

pub struct Store(Mutex<Connection>);

impl Store {
    pub fn open() -> rusqlite::Result<Self> {
        let connection = match directory().filter(|path| std::fs::create_dir_all(path).is_ok()) {
            Some(path) => Connection::open(path.join("desktop.sqlite3"))?,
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
        self.0.lock().ok()?
            .execute(
                "INSERT OR REPLACE INTO settings VALUES (1, ?1)",
                [serde_json::to_string(&preferences).ok()?],
            )
            .ok()?;
        Some(())
    }

    pub fn instance_list(&self, kind: &str) -> Instances {
        self.0.lock().ok().and_then(|db| {
            let data: String = db.query_row(
                "SELECT value FROM instance_lists WHERE kind=?1", [kind], |row| row.get(0),
            ).ok()?;
            serde_json::from_str(&data).ok()
        }).unwrap_or_default()
    }

    pub fn save_instance_list(&self, kind: &str, list: &Instances) -> Option<()> {
        self.0.lock().ok()?.execute(
            "INSERT OR REPLACE INTO instance_lists VALUES (?1, ?2)",
            params![kind, serde_json::to_string(list).ok()?],
        ).ok()?;
        Some(())
    }

    pub fn restoration_allowed(&self, network: Network, origin: &str) -> bool {
        self.0.lock().is_ok_and(|db| {
            db.query_row(
                "SELECT 1 FROM restore_sessions WHERE instance=?1",
                [instance_key(network, origin)],
                |_| Ok(()),
            ).is_ok()
        })
    }

    pub fn allow_restoration(&self, network: Network, origin: &str, allow: bool) -> Option<()> {
        let query = if allow {
            "INSERT OR IGNORE INTO restore_sessions VALUES (?1)"
        } else {
            "DELETE FROM restore_sessions WHERE instance=?1"
        };
        self.0.lock().ok()?.execute(query, [instance_key(network, origin)]).ok()?;
        Some(())
    }

    pub fn save_route(&self, settings: &Settings) -> Option<()> {
        // Only validated, unauthenticated SOCKS addresses and a public CA reference
        // reach this table. Older versions stored these options in the keyring.
        let route = Route {
            ca: settings.ca.clone(),
            ca_sha256: settings.ca_sha256.clone(),
            proxy: settings.proxy.clone(),
        };
        self.0.lock().ok()?.execute(
            "INSERT OR REPLACE INTO connection_routes VALUES (?1, ?2)",
            params![instance_key(settings.network, &settings.endpoint), serde_json::to_string(&route).ok()?],
        ).ok()?;
        Some(())
    }

    pub fn route(&self, settings: &mut Settings) {
        settings.ca.clear();
        settings.ca_sha256 = None;
        settings.proxy.clear();
        let key = instance_key(settings.network, &settings.endpoint);
        let stored: Option<String> = self.0.lock().ok().and_then(|db| {
            db.query_row("SELECT value FROM connection_routes WHERE instance=?1", [&key], |row| row.get(0)).ok()
        });
        if let Some(route) = stored.map(|data| serde_json::from_str::<Route>(&data).ok())
            .unwrap_or_else(|| legacy_route(&key))
        {
            settings.ca = route.ca;
            settings.ca_sha256 = route.ca_sha256;
            settings.proxy = route.proxy;
        }
    }
}

fn legacy_route(key: &str) -> Option<Route> {
    let _guard = VAULT.lock().ok()?;
    let data = Zeroizing::new(route_slot(key)?.get_secret().ok()?);
    serde_json::from_slice(&data).ok()
}

#[derive(Serialize, Deserialize)]
struct Route {
    ca: PathBuf,
    #[serde(default)]
    ca_sha256: Option<String>,
    proxy: String,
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
        };
        assert!(pins.verify("me", &peer).unwrap());
        let changed = Peer {
            user_id: 42,
            username: "alice-renamed".into(),
            crypto_public_key: "key-two".into(),
        };
        assert!(!pins.verify("me", &changed).unwrap());
        pins.reset("me", &changed).unwrap();
        assert!(pins.verify("me", &changed).unwrap());
        let other = Peer {
            user_id: 43,
            username: "alice-renamed".into(),
            crypto_public_key: "key-three".into(),
        };
        assert!(pins.verify("me", &other).unwrap());
    }

    #[test]
    fn default_settings_match_web_and_android_defaults() {
        let settings = Settings::default();
        assert!(settings.autoplay);
        assert!(!settings.square);
        assert_eq!(settings.theme, 0);
    }
}
