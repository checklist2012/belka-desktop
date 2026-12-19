use std::{path::PathBuf, sync::Mutex, time::Duration};

use belka_crypto::{Error, Pins};
use belka_protocol::{Network, Peer};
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
    pub theme: u8,
    pub square: bool,
    pub mute: bool,
    pub autoplay: bool,
    pub language: String,
    pub remember: bool,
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
            theme: 0,
            square: false,
            mute: false,
            autoplay: true,
            language: String::new(),
            remember: false,
            output_device: String::new(),
            noise_suppression: true,
        }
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

pub fn store_session(
    network: Network,
    origin: &str,
    user: &str,
    saved: &belka_api::SavedSession,
) -> Option<()> {
    let _guard = VAULT.lock().ok()?;
    let data = Zeroizing::new(serde_json::to_vec(saved).ok()?);
    session_slot(network, origin, user)?.set_secret(&data).ok()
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
        let mut connection = self.0.lock().ok()?;
        let transaction = connection.transaction().ok()?;
        let mut preferences = settings.clone();
        preferences.ca.clear();
        preferences.proxy.clear();
        transaction
            .execute(
                "INSERT OR REPLACE INTO settings VALUES (1, ?1)",
                [serde_json::to_string(&preferences).ok()?],
            )
            .ok()?;
        transaction.commit().ok()?;
        drop(connection);
        if settings.network != Network::Clear || !settings.proxy.is_empty() || !settings.ca.as_os_str().is_empty() {
            let _guard = VAULT.lock().ok()?;
            #[derive(Serialize, Deserialize)]
            struct Route {
                ca: PathBuf,
                proxy: String,
            }
            let route = Route {
                ca: settings.ca.clone(),
                proxy: settings.proxy.clone(),
            };
            let data = Zeroizing::new(serde_json::to_vec(&route).ok()?);
            route_slot(&instance_key(settings.network, &settings.endpoint))?.set_secret(&data).ok()?;
        }
        Some(())
    }

    pub fn route(&self, settings: &mut Settings) {
        #[derive(Deserialize)]
        struct Route {
            ca: PathBuf,
            proxy: String,
        }
        let Ok(_guard) = VAULT.lock() else {
            return;
        };
        let Some(entry) = route_slot(&instance_key(settings.network, &settings.endpoint)) else {
            return;
        };
        let Ok(raw) = entry.get_secret() else {
            return;
        };
        let data = Zeroizing::new(raw);
        if let Ok(route) = serde_json::from_slice::<Route>(&data) {
            settings.ca = route.ca;
            settings.proxy = route.proxy;
        }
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
