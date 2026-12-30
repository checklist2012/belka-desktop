use std::{
    ffi::OsString,
    io::Write,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Arc, Mutex,
    },
    time::Duration,
};

use belka_api::{Api, Error};
use belka_protocol::Network;
use futures_util::{stream::FuturesUnordered, StreamExt};
use serde_json::{json, Value};
use tokio::{
    io::AsyncWriteExt,
    process::{Child, Command},
    time::{self, Instant},
};
use zeroize::Zeroizing;

const PEERS: &str = include_str!("../../../assets/ygg-peers.json");
const UNREACHABLE: &str = "The instance did not respond";
const YGG_UNREACHABLE: &str = "Could not reach the instance through Yggdrasil";
const TLS: &str = "TLS verification failed. Check this instance’s certificate.";
const PROBE: Duration = Duration::from_secs(4);
const MAX_LOG: u64 = 256 * 1024;
static LOG: Mutex<()> = Mutex::new(());
static NODE_SLOT: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub struct Node {
    proxy: String,
    child: Mutex<Option<Child>>,
    lease: Mutex<Option<tokio::sync::MutexGuard<'static, ()>>>,
}

impl Node {
    pub fn stop(&self) {
        if let Ok(mut child) = self.child.lock() {
            if let Some(child) = child.as_mut() { let _ = child.start_kill(); }
        }
    }

    pub fn is_running(&self) -> bool {
        let Ok(mut guard) = self.child.lock() else { return true; };
        let Some(child) = guard.as_mut() else { return false; };
        if matches!(child.try_wait(), Ok(Some(_))) {
            guard.take();
            if let Ok(mut lease) = self.lease.lock() { lease.take(); }
            return false;
        }
        true
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        let child = self.child.get_mut().ok().and_then(Option::take);
        let lease = self.lease.get_mut().ok().and_then(Option::take);
        if let Some(mut child) = child {
            let _ = child.start_kill();
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn(async move { let _ = child.wait().await; drop(lease); });
            } else {
                // App is exiting; wait for the process to release its links.
                while matches!(child.try_wait(), Ok(None)) {
                    std::thread::sleep(Duration::from_millis(10));
                }
                drop(lease);
            }
        }
    }
}

pub fn log_path() -> Option<PathBuf> {
    Some(crate::store::directory()?.join("yggstack.log"))
}

fn log(event: &str) {
    if std::env::var("BELKA_DEBUG_YGG").ok().as_deref() != Some("1") { return; }
    let (Ok(_guard), Some(path)) = (LOG.lock(), log_path()) else {
        return;
    };
    if std::fs::metadata(&path).is_ok_and(|entry| entry.len() >= MAX_LOG) {
        let previous = path.with_extension("log.1");
        let _ = std::fs::remove_file(&previous);
        if std::fs::rename(&path, previous).is_err() {
            return;
        }
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "{} {event}", chrono::Utc::now().to_rfc3339());
    }
}

pub fn setup_error(error: Error) -> &'static str {
    match error {
        Error::Endpoint => "Enter an HTTPS instance URL without a path, query, or credentials",
        Error::Certificate => {
            "The certificate file must contain at least one valid PEM trust anchor"
        }
        Error::Proxy => "Enter a SOCKS5 host and port",
        _ => UNREACHABLE,
    }
}

pub fn is_unreachable(error: &str) -> bool {
    matches!(error, UNREACHABLE | YGG_UNREACHABLE)
}

pub async fn probe(api: &Api) -> Result<(), &'static str> {
    let attempt = async {
        match api.get::<Value>("/health").await {
            Err(Error::Http(code)) if code.as_u16() == 404 => api.get::<Value>("/stats").await,
            result => result,
        }
    };
    match time::timeout(PROBE, attempt).await {
        Ok(Ok(value)) if value.get("belka").and_then(Value::as_bool) == Some(true) || value.get("users").is_some_and(Value::is_number) => Ok(()),
        Ok(Ok(_)) => Err("The server did not return Belka statistics"),
        Ok(Err(error)) if error.is_tls_verification_failure() => Err(TLS),
        _ => Err(UNREACHABLE),
    }
}

pub async fn connect(
    endpoint: &str,
    proxy: &str,
    ca: &[u8],
    reusable: Option<Arc<Node>>,
    progress: impl Fn(&'static str, usize),
) -> Result<(Api, Option<Arc<Node>>), &'static str> {
    let direct = Api::new(endpoint, Network::Ygg, "", ca).map_err(setup_error)?;
    progress("Checking the instance…", 0);
    if !proxy.trim().is_empty() {
        let mut routes = Vec::new();
        for proxy in proxies(proxy) {
            routes.push(Api::new(endpoint, Network::Ygg, proxy, ca).map_err(setup_error)?);
        }
        return race(routes).await.map(|api| (api, None));
    }
    if let Some(node) = reusable.as_ref().filter(|node| node.is_running()) {
        let api = Api::new(endpoint, Network::Ygg, &node.proxy, ca).map_err(setup_error)?;
        progress("Waiting for Yggdrasil peers…", 1);
        let deadline = Instant::now() + Duration::from_secs(90);
        while Instant::now() < deadline && node.is_running() {
            match probe(&api).await {
                Ok(()) => return Ok((api, reusable.clone())),
                Err(error) if error == TLS => return Err(error),
                _ => time::sleep(Duration::from_millis(500)).await,
            }
        }
        if node.is_running() { return Err(YGG_UNREACHABLE); }
    }
    let routes = std::iter::once(direct)
        .chain(
            system_proxies()
                .iter()
                .filter_map(|proxy| Api::new(endpoint, Network::Ygg, proxy, ca).ok()),
        )
        .collect();
    match race(routes).await {
        Ok(api) => return Ok((api, None)),
        Err(error) if error == TLS => return Err(error),
        Err(_) => {}
    }
    embedded(endpoint, ca, progress).await
}

pub async fn embedded(
    endpoint: &str,
    ca: &[u8],
    progress: impl Fn(&'static str, usize),
) -> Result<(Api, Option<Arc<Node>>), &'static str> {
    progress("Starting Yggdrasil…", 0);
    let peers: Vec<String> =
        serde_json::from_str(PEERS).map_err(|_| "Could not read the bundled peer list")?;
    if peers.is_empty() { return Err("Could not read the bundled peer list"); }
    let mut config = new_config().await?;
    let key = config["PrivateKey"].as_str().ok_or("yggstack did not generate a usable configuration")?;
    let generated = Zeroizing::new(key.to_owned());
    let failure = "Could not initialize the Yggdrasil identity";
    let key = time::timeout(Duration::from_secs(10), tokio::task::spawn_blocking(move || identity(generated)))
        .await.map_err(|_| failure)?.map_err(|_| failure)??;
    config["PrivateKey"] = json!(key.as_str());
    config["IfMTU"] = json!(65535);
    config["NodeInfoPrivacy"] = json!(true);
    config["MulticastInterfaces"] = json!([]);
    config["Listen"] = json!([]);
    config["InterfacePeers"] = json!({});
    config["AdminListen"] = json!("none");
    config["Peers"] = json!(peers);
    let (api, node) = spawn(endpoint, ca, &config).await?;
    progress("Waiting for Yggdrasil peers…", 1);
    let deadline = Instant::now() + Duration::from_secs(90);
    while Instant::now() < deadline && node.is_running() {
        match probe(&api).await {
            Ok(()) => return Ok((api, Some(node))),
            Err(error) if error == TLS => return Err(error),
            _ => time::sleep(Duration::from_millis(500)).await,
        }
    }
    log("Yggdrasil convergence timed out");
    Err(YGG_UNREACHABLE)
}

pub async fn embedded_fast(endpoint: &str, ca: &[u8]) -> Result<(Api, Option<Arc<Node>>), &'static str> {
    embedded(endpoint, ca, |_, _| {}).await
}

fn proxies(list: &str) -> impl Iterator<Item = &str> {
    list.split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
}

fn system_proxies() -> Vec<String> {
    ["BELKA_SYSTEM_SOCKS", "YGGDRASIL_SOCKS"]
        .into_iter()
        .filter_map(|key| std::env::var(key).ok())
        .filter(|value| !value.trim().is_empty())
        .chain(["127.0.0.1:1080".into()])
        .collect()
}

async fn race(routes: Vec<Api>) -> Result<Api, &'static str> {
    let mut checks: FuturesUnordered<_> = routes
        .into_iter()
        .map(|api| async move { probe(&api).await.map(|()| api) })
        .collect();
    let mut failure = UNREACHABLE;
    while let Some(answer) = checks.next().await {
        match answer {
            Ok(api) => return Ok(api),
            Err(error) if failure == UNREACHABLE => failure = error,
            Err(_) => {}
        }
    }
    Err(failure)
}

pub async fn alternate(endpoint: &str, list: &str, ca: &[u8], current: &Api) -> Option<Api> {
    let routes = if list.trim().is_empty() {
        let mut routes = system_proxies();
        routes.push(String::new());
        routes
    } else {
        proxies(list).map(str::to_owned).collect()
    };
    let routes = routes
        .iter()
        .filter_map(|proxy| Api::new(endpoint, Network::Ygg, proxy, ca).ok())
        .filter(|candidate| !current.same_proxy_as(candidate))
        .collect();
    race(routes).await.ok()
}

/// A live embedded node manages its own peer failover without replacing the process.
pub async fn alternate_prepared(
    endpoint: &str,
    list: &str,
    ca: &[u8],
    current: &Api,
    node: Option<&Arc<Node>>,
) -> Option<(Api, Option<Arc<Node>>)> {
    if node.is_some_and(|node| node.is_running()) { return None; }
    if let Some(api) = alternate(endpoint, list, ca, current).await { return Some((api, None)); }
    if !list.trim().is_empty() { return None; }
    embedded_fast(endpoint, ca).await.ok()
}

#[cfg(not(target_os = "macos"))]
fn identity(generated: Zeroizing<String>) -> Result<Zeroizing<String>, &'static str> {
    static IDENTITY: Mutex<()> = Mutex::new(());
    let failure = "Could not access the Yggdrasil identity in the system keychain";
    let _guard = IDENTITY.lock().map_err(|_| failure)?;
    let entry = keyring::Entry::new("Belka Desktop", "yggstack-identity").map_err(|_| failure)?;
    match entry.get_password() {
        Ok(key) => Ok(Zeroizing::new(key)),
        Err(keyring::Error::NoEntry) => {
            entry.set_password(&generated).map_err(|_| failure)?;
            Ok(generated)
        }
        Err(_) => Err(failure),
    }
}

#[cfg(target_os = "macos")]
fn identity(generated: Zeroizing<String>) -> Result<Zeroizing<String>, &'static str> {
    static IDENTITY: Mutex<()> = Mutex::new(());
    let failure = "Could not save the local Yggdrasil identity";
    let _guard = IDENTITY.lock().map_err(|_| failure)?;
    let path = crate::store::directory().ok_or(failure)?.join("ygg-identity");
    match std::fs::read_to_string(&path) {
        Ok(key) if !key.trim().is_empty() => Ok(Zeroizing::new(key)),
        Ok(_) => Err(failure),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            crate::store::write_private(&path, generated.as_bytes()).map_err(|_| failure)?;
            Ok(generated)
        }
        Err(_) => Err(failure),
    }
}

fn adjacent(path: &Path) -> PathBuf {
    path.with_file_name(if cfg!(windows) {
        "yggstack.exe"
    } else {
        "yggstack"
    })
}

fn binary() -> OsString {
    if let Some(path) = std::env::var_os("BELKA_YGGSTACK") {
        return path;
    }
    std::env::current_exe()
        .ok()
        .map(|path| adjacent(&path))
        .filter(|path| path.is_file())
        .map_or_else(
            || {
                if cfg!(windows) {
                    "yggstack.exe".into()
                } else {
                    "yggstack".into()
                }
            },
            PathBuf::into_os_string,
        )
}

pub async fn check_binary() -> bool {
    std::env::current_exe().is_ok_and(|exe| binary() == adjacent(&exe))
        && new_config()
            .await
            .is_ok_and(|config| config["PrivateKey"].is_string())
}

fn command() -> Command {
    let mut command = Command::new(binary());
    command.kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    command
}

async fn new_config() -> Result<Value, &'static str> {
    let output = time::timeout(
        Duration::from_secs(5),
        command().args(["-genconf", "-json"]).output(),
    )
    .await
    .map_err(|_| "yggstack did not generate a usable configuration")?
    .map_err(|_| "Install yggstack, connect a system node, or enter a SOCKS5 address")?;
    let body = Zeroizing::new(output.stdout);
    if !output.status.success() {
        return Err("yggstack did not generate a usable configuration");
    }
    serde_json::from_slice(&body).map_err(|_| "yggstack did not generate a usable configuration")
}

async fn spawn(
    endpoint: &str,
    ca: &[u8],
    config: &Value,
) -> Result<(Api, Arc<Node>), &'static str> {
    let proxy = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .map_err(|_| "Could not reserve a SOCKS5 port")?
        .to_string();
    let api = Api::new(endpoint, Network::Ygg, &proxy, ca).map_err(setup_error)?;
    let lease = time::timeout(Duration::from_secs(5), NODE_SLOT.lock())
        .await.map_err(|_| "Yggdrasil node is already running")?;
    let mut cmd = command();
    cmd.args(["-useconf", "-socks", &proxy, "-loglevel", "error", "-belka-leaf"]);
    if let Some(dir) = crate::store::directory() {
        let _ = std::fs::create_dir_all(&dir);
        cmd.arg("-belka-peer-state").arg(dir.join("ygg-peer-last"));
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Could not start yggstack")?;
    let stdin = child.stdin.take();
    let node = Arc::new(Node { proxy, child: Mutex::new(Some(child)), lease: Mutex::new(Some(lease)) });
    let mut stdin = stdin.ok_or("Could not configure yggstack")?;
    let body =
        Zeroizing::new(serde_json::to_vec(config).map_err(|_| "Could not configure yggstack")?);
    stdin
        .write_all(&body)
        .await
        .map_err(|_| "Could not configure yggstack")?;
    drop(stdin);
    Ok((api, node))
}
