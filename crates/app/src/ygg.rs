use std::{process::Stdio, time::Duration};

use belka_api::Api;
use belka_protocol::Network;
use serde_json::{json, Value};
use tokio::{
    io::AsyncWriteExt,
    process::{Child, Command},
    time::{self, Instant},
};
use zeroize::Zeroizing;

const PEERS: &str = include_str!("../../../assets/ygg-peers.json");

pub async fn connect(
    endpoint: &str,
    proxy: &str,
    ca: &[u8],
) -> Result<(Api, Option<Child>), String> {
    let candidates: Vec<_> = proxies(proxy).collect();
    if let Some(first) = candidates.first() {
        let configured = Api::new(endpoint, Network::Ygg, first, ca).map_err(|e| e.to_string())?;
        if candidates.len() == 1 {
            return Ok((configured, None));
        }
        return alternate(endpoint, proxy, ca, None)
            .await
            .map(|api| (api, None))
            .ok_or_else(|| "No configured SOCKS5 route reached this instance".into());
    }
    // 1. An existing system node may expose a TUN route (direct TLS), or a
    // local SOCKS5 listener. Probe both before starting a bundled process.
    let direct = Api::new(endpoint, Network::Ygg, "", ca).map_err(|e| e.to_string())?;
    if matches!(
        time::timeout(Duration::from_secs(5), direct.get::<Value>("/stats")).await,
        Ok(Ok(_))
    ) {
        return Ok((direct, None));
    }
    let system_listeners = {
        let mut listeners = Vec::new();
        for key in ["BELKA_SYSTEM_SOCKS", "YGGDRASIL_SOCKS"] {
            if let Ok(value) = std::env::var(key) {
                if !value.trim().is_empty() {
                    listeners.push(value.trim().to_owned());
                }
            }
        }
        listeners.push("127.0.0.1:1080".to_owned());
        listeners
    };
    for listener in system_listeners {
        let Ok(api) = Api::new(endpoint, Network::Ygg, &listener, ca) else {
            continue;
        };
        if matches!(
            time::timeout(Duration::from_secs(4), api.get::<Value>("/stats")).await,
            Ok(Ok(_))
        ) {
            return Ok((api, None));
        }
    }
    let end = Instant::now() + Duration::from_secs(180);
    let mut peers: Vec<String> =
        serde_json::from_str(PEERS).map_err(|_| "Could not read the bundled peer list")?;
    let key = tokio::task::spawn_blocking(load_key)
        .await
        .map_err(|_| "Could not load the Yggdrasil identity".to_owned())??;
    let mut config = new_config().await?;
    if let Some(key) = &key {
        config["PrivateKey"] = json!(key.as_str());
    } else if let Some(generated) = config["PrivateKey"].as_str() {
        let generated = Zeroizing::new(generated.to_owned());
        tokio::task::spawn_blocking(move || store_key(generated.as_str()))
            .await
            .map_err(|_| "Could not save the Yggdrasil identity".to_owned())??;
    }
    config["IfMTU"] = json!(65535);
    config["NodeInfoPrivacy"] = json!(true);
    config["MulticastInterfaces"] = json!([]);
    config["AdminListen"] = json!("none");
    let mut previous = None;
    let mut restart = Duration::from_secs(45);
    for _ in 0..9 {
        let (mut child, api) = spawn(endpoint, ca, &mut config, &peers).await?;
        let next = (Instant::now() + restart).min(end);
        while Instant::now() < next {
            if child
                .try_wait()
                .map_err(|_| "Could not query yggstack")?
                .is_some()
            {
                break;
            }
            if matches!(
                time::timeout(Duration::from_secs(4), api.get::<Value>("/stats")).await,
                Ok(Ok(_))
            ) {
                return Ok((api, Some(child)));
            }
            time::sleep(Duration::from_secs(1)).await;
        }
        if Instant::now() >= end {
            break;
        }
        previous.replace(child);
        let count = peers.len();
        if count > 0 {
            peers.rotate_left(4 % count);
        }
        restart = restart.mul_f32(1.5).min(Duration::from_secs(120));
    }
    Err(
        "Could not reach the instance through Yggdrasil. Check its address and TLS trust anchor."
            .to_owned(),
    )
}

fn proxies(list: &str) -> impl Iterator<Item = &str> {
    list.split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
}

pub async fn alternate(
    endpoint: &str,
    list: &str,
    ca: &[u8],
    current: Option<&Api>,
) -> Option<Api> {
    use futures_util::{stream::FuturesUnordered, StreamExt};
    let mut checks: FuturesUnordered<_> = proxies(list)
        .filter_map(|proxy| Api::new(endpoint, Network::Ygg, proxy, ca).ok())
        .filter(|candidate| current.is_none_or(|current| !current.same_proxy_as(candidate)))
        .map(|api| async move {
            matches!(
                time::timeout(Duration::from_secs(6), api.get::<Value>("/stats")).await,
                Ok(Ok(_))
            )
            .then_some(api)
        })
        .collect();
    while let Some(answer) = checks.next().await {
        if answer.is_some() {
            return answer;
        }
    }
    None
}

fn load_key() -> Result<Option<Zeroizing<String>>, String> {
    let entry = keyring::Entry::new("Belka Desktop", "yggstack-identity")
        .map_err(|error| format!("Could not open the Yggdrasil identity in the keyring: {error}"))?;
    match entry.get_password() {
        Ok(password) => Ok(Some(Zeroizing::new(password))),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(format!(
            "Could not read the Yggdrasil identity from the keyring: {error}"
        )),
    }
}

fn store_key(key: &str) -> Result<(), String> {
    let entry = keyring::Entry::new("Belka Desktop", "yggstack-identity")
        .map_err(|error| format!("Could not open the Yggdrasil identity in the keyring: {error}"))?;
    entry
        .set_password(key)
        .map_err(|error| format!("Could not save the Yggdrasil identity in the keyring: {error}"))
}

fn binary() -> std::ffi::OsString {
    std::env::var_os("BELKA_YGGSTACK").unwrap_or_else(|| "yggstack".into())
}

async fn new_config() -> Result<Value, String> {
    let output = Command::new(binary())
        .args(["-genconf", "-json"])
        .kill_on_drop(true)
        .output()
        .await
        .map_err(|_| {
            "Install yggstack, connect a system node, or enter a SOCKS5 address".to_owned()
        })?;
    let output = Zeroizing::new(output.stdout);
    serde_json::from_slice(&output)
        .map_err(|_| "yggstack did not generate a usable configuration".to_owned())
}

async fn spawn(
    endpoint: &str,
    ca: &[u8],
    config: &mut Value,
    peers: &[String],
) -> Result<(Child, Api), String> {
    config["Peers"] = json!(peers);
    let address = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .map_err(|_| "Could not reserve a SOCKS5 port")?;
    let proxy = address.to_string();
    let api = Api::new(endpoint, Network::Ygg, &proxy, ca).map_err(|e| e.to_string())?;
    let mut child = Command::new(binary())
        .args(["-useconf", "-socks", &proxy, "-loglevel", "error"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| "Could not start yggstack")?;
    let mut stdin = child.stdin.take().ok_or("Could not configure yggstack")?;
    let body = Zeroizing::new(
        serde_json::to_vec(config).map_err(|_| "Could not encode yggstack settings")?,
    );
    stdin
        .write_all(&body)
        .await
        .map_err(|_| "Could not configure yggstack")?;
    drop(stdin);
    Ok((child, api))
}
