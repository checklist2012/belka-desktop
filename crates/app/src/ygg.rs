use std::{
    ffi::OsString,
    io::Write,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        atomic::{AtomicUsize, Ordering},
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
static NEXT_PEER_GROUP: AtomicUsize = AtomicUsize::new(0);

pub struct Node {
    proxy: String,
    _child: Mutex<Child>,
}

impl Node {
    pub fn stop(&self) {
        if let Ok(mut child) = self._child.lock() {
            let _ = child.start_kill();
        }
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        if let Ok(child) = self._child.get_mut() {
            let _ = child.start_kill();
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
    if let Some(node) = &reusable {
        let api = Api::new(endpoint, Network::Ygg, &node.proxy, ca).map_err(setup_error)?;
        match probe(&api).await {
            Ok(()) => return Ok((api, reusable)),
            Err(error) if error == TLS => return Err(error),
            Err(_) => {
                // A failed probe need not mean the existing node died.
                // Keep it alive while checking independent routes.
                if probe(&api).await.is_ok() { return Ok((api, reusable)); }
            }
        }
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
    if reusable.is_some() {
        embedded_with(endpoint, ca, Duration::from_secs(65), Duration::from_secs(14),
            Duration::from_secs(20), 4, false, progress).await
    } else {
        embedded(endpoint, ca, progress).await
    }
}

pub async fn embedded(
    endpoint: &str,
    ca: &[u8],
    progress: impl Fn(&'static str, usize),
) -> Result<(Api, Option<Arc<Node>>), &'static str> {
    embedded_with(
        endpoint,
        ca,
        Duration::from_secs(65),
        Duration::from_secs(14),
        Duration::from_secs(20),
        4,
        true,
        progress,
    )
    .await
}

/// Faster asynchronous rebuild used when the current Yggdrasil branch fails:
/// rotate peer groups every few seconds using a distinct temporary identity.
pub async fn embedded_fast(
    endpoint: &str,
    ca: &[u8],
) -> Result<(Api, Option<Arc<Node>>), &'static str> {
    embedded_with(
        endpoint,
        ca,
        Duration::from_secs(60),
        Duration::from_secs(12),
        Duration::from_secs(18),
        4,
        false,
        |_, _| {},
    )
    .await
}

async fn embedded_with(
    endpoint: &str,
    ca: &[u8],
    max_duration: Duration,
    initial_interval: Duration,
    max_interval: Duration,
    attempts: usize,
    reuse_identity: bool,
    progress: impl Fn(&'static str, usize),
) -> Result<(Api, Option<Arc<Node>>), &'static str> {
    let deadline = Instant::now() + max_duration;
    progress("Starting Yggdrasil…", 0);
    let peers: Vec<String> =
        serde_json::from_str(PEERS).map_err(|_| "Could not read the bundled peer list")?;
    if peers.is_empty() {
        return Err("Could not read the bundled peer list");
    }
    let mut config = new_config().await?;
    if let Some(key) = config["PrivateKey"].as_str() {
        // Fast failover may run alongside the original node; use its freshly
        // generated identity rather than announcing the same key twice.
        if reuse_identity {
            let generated = Zeroizing::new(key.to_owned());
            let failure = "Could not initialize the Yggdrasil identity";
            let key = time::timeout(
                Duration::from_secs(10),
                tokio::task::spawn_blocking(move || identity(generated)),
            )
            .await
            .map_err(|_| failure)?
            .map_err(|_| failure)??;
            config["PrivateKey"] = json!(key.as_str());
        }
    } else {
        return Err("yggstack did not generate a usable configuration");
    }
    config["IfMTU"] = json!(65535);
    config["NodeInfoPrivacy"] = json!(true);
    config["MulticastInterfaces"] = json!([]);
    config["Listen"] = json!([]);
    config["InterfacePeers"] = json!({});
    config["AdminListen"] = json!("none");
    let result = time::timeout_at(deadline, async {
        let mut interval = initial_interval;
        for attempt in 1..=attempts {
            progress("Waiting for Yggdrasil peers…", attempt);
            log(&format!("starting peer group {attempt}"));
            // Six peers per attempt gives more independent branches than four
            // and converges faster when one peer/route is down.
            let group_size = 8.min(peers.len());
            let offset = if attempt == 1 {
                let saved = crate::store::directory().and_then(|dir| std::fs::read_to_string(dir.join("ygg-peer-offset")).ok())
                    .and_then(|text| text.trim().parse::<usize>().ok());
                saved.unwrap_or_else(|| NEXT_PEER_GROUP.fetch_add(group_size, Ordering::Relaxed)) % peers.len()
            } else {
                NEXT_PEER_GROUP.fetch_add(group_size, Ordering::Relaxed) % peers.len()
            };
            NEXT_PEER_GROUP.store(offset + group_size, Ordering::Relaxed);
            let group: Vec<_> = peers.iter().cycle().skip(offset).take(group_size).collect();
            config["Peers"] = json!(group);
            let (mut child, api, proxy) = spawn(endpoint, ca, &config).await?;
            let retry = Instant::now() + interval;
            while Instant::now() < retry {
                if child
                    .try_wait()
                    .map_err(|_| "Could not query yggstack")?
                    .is_some()
                {
                    log("yggstack exited");
                    time::sleep(Duration::from_millis(400)).await;
                    break;
                }
                match time::timeout_at(retry, probe(&api)).await {
                    Ok(Ok(())) => {
                        log("instance probe succeeded");
                        if let Some(dir) = crate::store::directory() {
                            let _ = std::fs::create_dir_all(&dir);
                            let _ = std::fs::write(dir.join("ygg-peer-offset"), offset.to_string());
                        }
                        return Ok((
                            api,
                            Some(Arc::new(Node {
                                proxy,
                                _child: Mutex::new(child),
                            })),
                        ));
                    }
                    Ok(Err(error)) if error == TLS => {
                        log("TLS verification failed");
                        return Err(error);
                    }
                    _ => {}
                }
                time::sleep(Duration::from_millis(500)).await;
            }
            // Never run two nodes with the same private key.
            let _ = child.kill().await;
            interval = interval.mul_f32(1.4).min(max_interval);
        }
        Err(YGG_UNREACHABLE)
    })
    .await;
    result.unwrap_or_else(|_| {
        log("Yggdrasil convergence timed out");
        Err(YGG_UNREACHABLE)
    })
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

/// Failover for an already-configured Yggdrasil session: races every external
/// route (configured/system SOCKS or direct) against a freshly rebuilt embedded
/// node with rotated peer groups. The old transport stays untouched until one
/// candidate answers `/stats`.
pub async fn alternate_prepared(
    endpoint: &str,
    list: &str,
    ca: &[u8],
    current: &Api,
) -> Option<(Api, Option<Arc<Node>>)> {
    // Explicitly consume a completed future, even when it returns None.
    // Re-polling a completed async future after both routes fail can panic.
    let mut external = Box::pin(alternate(endpoint, list, ca, current));
    let mut embedded = Box::pin(embedded_fast(endpoint, ca));
    tokio::select! {
        result = &mut external => match result {
            Some(api) => Some((api, None)),
            None => embedded.await.ok(),
        },
        result = &mut embedded => match result {
            Ok(pair) => Some(pair),
            Err(_) => external.await.map(|api| (api, None)),
        },
    }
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
) -> Result<(Child, Api, String), &'static str> {
    let proxy = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .map_err(|_| "Could not reserve a SOCKS5 port")?
        .to_string();
    let api = Api::new(endpoint, Network::Ygg, &proxy, ca).map_err(setup_error)?;
    let mut child = command()
        .args(["-useconf", "-socks", &proxy, "-loglevel", "error"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Could not start yggstack")?;
    let mut stdin = child.stdin.take().ok_or("Could not configure yggstack")?;
    let body =
        Zeroizing::new(serde_json::to_vec(config).map_err(|_| "Could not configure yggstack")?);
    stdin
        .write_all(&body)
        .await
        .map_err(|_| "Could not configure yggstack")?;
    drop(stdin);
    Ok((child, api, proxy))
}
