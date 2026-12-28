use std::{
    collections::HashMap,
    io::Cursor,
    sync::{Arc, Mutex},
    time::Duration,
};

use belka_crypto::{Pins, Session};
use belka_protocol::{
    Account, CallEvent, Command, Event, Login, Network, Peer, Profile, Registration, VoiceMessage,
    WrappedIdentity,
};
use futures_util::{SinkExt, StreamExt};
use reqwest::{
    Client, Method, StatusCode, Url,
    header::{COOKIE, HeaderMap, SET_COOKIE},
};
use rustls::{
    client::WebPkiServerVerifier,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    pki_types::{CertificateDer, ServerName, UnixTime},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio::{net::TcpStream, sync::mpsc, time};
use tokio_tungstenite::{
    Connector, MaybeTlsStream, WebSocketStream,
    tungstenite::{self, client::IntoClientRequest, http::HeaderValue, protocol::WebSocketConfig},
};
use zeroize::{Zeroize, Zeroizing};

mod socks_http;
use socks_http::SocksHttp;

pub type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

const ROUTER_CERT_PEM: &[u8] = include_bytes!("../../../assets/router_certificate.pem");
const ROUTER_YGG_HOST: &str = "200:da75:eb68:e589:12a9:ce76:3092:a3c8";

fn pinned_router_certificate() -> Result<CertificateDer<'static>, Error> {
    rustls_pemfile::certs(&mut Cursor::new(ROUTER_CERT_PEM))
        .next()
        .transpose()
        .map_err(|_| Error::Certificate)?
        .ok_or(Error::Certificate)
}

/// Trusts the built-in Belka router certificate only when it is presented for
/// the built-in Yggdrasil address, and only while the certificate is valid.
/// Every other host or certificate still uses normal WebPKI verification.
#[derive(Debug)]
struct PinnedRouterVerifier {
    inner: Arc<WebPkiServerVerifier>,
    pinned: CertificateDer<'static>,
}

impl PinnedRouterVerifier {
    fn new(inner: Arc<WebPkiServerVerifier>) -> Result<Self, Error> {
        Ok(Self {
            inner,
            pinned: pinned_router_certificate()?,
        })
    }
}

impl ServerCertVerifier for PinnedRouterVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if server_name.to_str() == ROUTER_YGG_HOST && end_entity.as_ref() == self.pinned.as_ref() {
            let (_, cert) =
                x509_parser::parse_x509_certificate(self.pinned.as_ref()).map_err(|_| {
                    rustls::Error::InvalidCertificate(rustls::CertificateError::BadEncoding)
                })?;
            let seconds = now.as_secs() as i64;
            if seconds < cert.validity().not_before.timestamp() {
                return Err(rustls::Error::InvalidCertificate(
                    rustls::CertificateError::NotValidYet,
                ));
            }
            if seconds > cert.validity().not_after.timestamp() {
                return Err(rustls::Error::InvalidCertificate(
                    rustls::CertificateError::Expired,
                ));
            }
            return Ok(ServerCertVerified::assertion());
        }
        self.inner
            .verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now)
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

#[derive(Serialize, Deserialize)]
pub struct SavedSession {
    origin: String,
    #[serde(default)]
    network: Option<Network>,
    username: String,
    user_id: i64,
    token: String,
    identity: WrappedIdentity,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    device_key: Vec<u8>,
}

impl SavedSession {
    pub fn username(&self) -> &str { &self.username }

    pub fn enable_device_restore(&mut self, session: &Session) -> Result<(), Error> {
        if self.user_id != session.id
            || self.username != session.username
            || self.identity.crypto_public_key != session.public_key
        {
            return Err(Error::Unauthorized);
        }
        self.device_key.zeroize();
        self.device_key = session.export_device_key()?.to_vec();
        Ok(())
    }
}

impl Drop for SavedSession {
    fn drop(&mut self) {
        self.token.zeroize();
        self.device_key.zeroize();
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Enter an HTTPS instance URL without a path, query, or credentials")]
    Endpoint,
    #[error("Enter a SOCKS5 host and port")]
    Proxy,
    #[error("The certificate file must contain at least one valid PEM trust anchor")]
    Certificate,
    #[error("Session expired or credentials were rejected")]
    Unauthorized,
    #[error("This action is forbidden")]
    Forbidden,
    #[error("Membership changed")]
    Conflict,
    #[error("Too many requests; try again later")]
    RateLimited,
    #[error("Enter your two-factor authentication code")]
    Totp,
    #[error("{0}")]
    BootstrapRequired(String),
    #[error("The server returned HTTP {0}")]
    Http(StatusCode),
    #[error("Could not complete the HTTP request")]
    Request(#[from] reqwest::Error),
    #[error("Could not complete the HTTP request")]
    Transport(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("WebSocket connection closed or failed")]
    Socket,
    #[error("Server did not complete the media-ticket handshake")]
    Ticket,
    #[error("The voice invitation is no longer available")]
    Invitation,
    #[error(transparent)]
    Crypto(#[from] belka_crypto::Error),
    #[error("Could not start authentication")]
    Worker,
}

impl Error {
    pub fn is_tls_verification_failure(&self) -> bool {
        let mut source = std::error::Error::source(self);
        while let Some(cause) = source {
            if matches!(
                cause.downcast_ref::<rustls::Error>(),
                Some(rustls::Error::InvalidCertificate(_))
            ) {
                return true;
            }
            source = cause
                .downcast_ref::<std::io::Error>()
                .and_then(std::io::Error::get_ref)
                .map(|inner| inner as &dyn std::error::Error)
                .or_else(|| cause.source());
        }
        false
    }
}

#[derive(Default)]
struct Jar(Mutex<HashMap<String, String>>);

impl Jar {
    fn store_from(&self, headers: &HeaderMap) {
        let Ok(mut jar) = self.0.lock() else {
            return;
        };
        for value in headers.get_all(SET_COOKIE) {
            let Ok(text) = value.to_str() else { continue };
            let Some(pair) = text.split(';').next() else {
                continue;
            };
            let Some((name, value)) = pair.split_once('=') else {
                continue;
            };
            let (name, value) = (name.trim(), value.trim());
            if name.is_empty() {
                continue;
            }
            if value.is_empty() {
                jar.remove(name);
            } else {
                jar.insert(name.to_owned(), value.to_owned());
            }
        }
    }

    fn set(&self, name: &str, value: &str) {
        if let Ok(mut jar) = self.0.lock() {
            jar.insert(name.to_owned(), value.to_owned());
        }
    }

    fn header(&self) -> Option<HeaderValue> {
        let jar = self.0.lock().ok()?;
        let mut parts: Vec<_> = jar
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        parts.sort();
        (!parts.is_empty())
            .then(|| HeaderValue::from_str(&parts.join("; ")).ok())
            .flatten()
    }
}

#[derive(Clone)]
pub struct Api {
    origin: Url,
    network: Network,
    client: Client,
    socks_http: Option<SocksHttp>,
    proxy: Option<(String, u16)>,
    tls: Arc<rustls::ClientConfig>,
    token: Option<Arc<Zeroizing<String>>>,
    jar: Arc<Jar>,
    timeout: Duration,
}

impl Api {
    pub fn parse_origin(origin: &str, network: Network) -> Result<Url, Error> {
        let origin = Url::parse(origin.trim()).map_err(|_| Error::Endpoint)?;
        let loopback = matches!(origin.host(), Some(url_host) if match url_host {
            url::Host::Ipv4(ip) => ip.is_loopback(),
            url::Host::Ipv6(ip) => ip.is_loopback(),
            url::Host::Domain(host) => host == "localhost",
        });
        if (origin.scheme() != "https"
            && !(loopback && origin.scheme() == "http" && network == Network::Clear))
            || origin.path() != "/"
            || origin.query().is_some()
            || origin.fragment().is_some()
            || !origin.username().is_empty()
            || origin.password().is_some()
            || !origin.has_host()
        {
            return Err(Error::Endpoint);
        }
        Ok(origin)
    }

    pub fn new(origin: &str, network: Network, proxy: &str, ca_pem: &[u8]) -> Result<Self, Error> {
        let origin = Self::parse_origin(origin, network)?;
        let timeout = Duration::from_secs(if network == Network::Ygg { 30 } else { 10 });
        let mut builder = Client::builder()
            .https_only(origin.scheme() == "https")
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(timeout)
            .timeout(timeout);
        let proxy_url = if network == Network::Ygg && !proxy.trim().is_empty() {
            let url =
                Url::parse(&format!("socks5h://{}", proxy.trim())).map_err(|_| Error::Proxy)?;
            let (Some(host), Some(port)) = (url.host_str(), url.port()) else {
                return Err(Error::Proxy);
            };
            if !matches!(url.path(), "" | "/")
                || !url.username().is_empty()
                || url.password().is_some()
                || url.query().is_some()
                || url.fragment().is_some()
                || port == 0
            {
                return Err(Error::Proxy);
            }
            Some((url.clone(), host.trim_matches(['[', ']']).to_owned(), port))
        } else {
            None
        };
        let mut roots =
            rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        if !ca_pem.is_empty() {
            let certs = rustls_pemfile::certs(&mut Cursor::new(ca_pem))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| Error::Certificate)?;
            if certs.is_empty() {
                return Err(Error::Certificate);
            }
            for cert in certs {
                roots.add(cert).map_err(|_| Error::Certificate)?;
            }
        }
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let webpki = WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider.clone())
            .build()
            .map_err(|_| Error::Certificate)?;
        let verifier: Arc<dyn ServerCertVerifier> = if network == Network::Ygg {
            Arc::new(PinnedRouterVerifier::new(webpki)?)
        } else {
            webpki
        };
        let tls = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|_| Error::Certificate)?
            .dangerous()
            .with_custom_certificate_verifier(verifier)
            .with_no_client_auth();
        builder = builder.use_preconfigured_tls(tls.clone());
        let mut socks_http = None;
        let proxy = if let Some((url, host, port)) = proxy_url {
            if matches!(origin.host(), Some(url::Host::Ipv6(_))) {
                // Reqwest passes bracketed IPv6 literals to Rustls with SOCKS.
                // Hyper-Rustls handles the original IP and verifies its SAN.
                socks_http = Some(SocksHttp::new(&url, tls.clone())?);
            } else {
                builder = builder.proxy(reqwest::Proxy::all(url).map_err(|_| Error::Proxy)?);
            }
            Some((host, port))
        } else {
            None
        };
        Ok(Self {
            origin,
            network,
            client: builder.build()?,
            socks_http,
            proxy,
            tls: Arc::new(tls),
            token: None,
            jar: Arc::new(Jar::default()),
            timeout,
        })
    }

    pub fn origin(&self) -> &str {
        self.origin.as_str()
    }

    pub fn network(&self) -> Network {
        self.network
    }

    pub fn same_proxy_as(&self, other: &Self) -> bool {
        self.proxy == other.proxy
    }

    pub fn move_session_to(&self, mut transport: Self) -> Result<Self, Error> {
        if self.network != transport.network || self.origin != transport.origin {
            return Err(Error::Endpoint);
        }
        transport.token = self.token.clone();
        // Each session owns its cookie jar; unrelated clones must not leak
        // one account's session cookie into another client.
        let jar = Arc::new(Jar::default());
        if let Ok(cookies) = self.jar.0.lock() {
            for (name, value) in cookies.iter() {
                jar.set(name, value);
            }
        }
        transport.jar = jar;
        Ok(transport)
    }

    pub fn with_token(mut self, token: Zeroizing<String>) -> Self {
        // A fresh jar prevents session cookies from a pooled transport or
        // anonymous clone leaking into the authenticated session.
        let jar = Arc::new(Jar::default());
        jar.set("belka_session", token.as_str());
        self.jar = jar;
        self.token = Some(Arc::new(token));
        self
    }

    pub fn matches_session(&self, saved: &SavedSession) -> bool {
        self.origin.as_str() == saved.origin
            && saved.network.is_none_or(|network| network == self.network)
            && self
                .token
                .as_ref()
                .is_some_and(|token| token.as_str() == saved.token)
    }

    pub async fn resume(
        self,
        saved: &SavedSession,
        username: &str,
        password: Zeroizing<String>,
    ) -> Result<(Self, Arc<Session>), Error> {
        if username != saved.username {
            return Err(Error::Unauthorized);
        }
        let (api, current) = self.validate_saved(saved).await?;
        let identity = saved.identity.clone();
        let session = tokio::task::spawn_blocking(move || {
            Session::unlock(current.id, current.username, identity, &password)
        })
        .await
        .map_err(|_| Error::Worker)??;
        Ok((api, Arc::new(session)))
    }

    pub async fn resume_device(self, saved: &SavedSession) -> Result<(Self, Arc<Session>), Error> {
        let (api, current) = self.validate_saved(saved).await?;
        let session = Session::from_device_key(
            current.id,
            current.username,
            saved.identity.crypto_public_key.clone(),
            &saved.device_key,
        )?;
        Ok((api, Arc::new(session)))
    }

    async fn validate_saved(self, saved: &SavedSession) -> Result<(Self, Profile), Error> {
        if self.origin.as_str() != saved.origin
            || saved.network.is_some_and(|network| network != self.network)
        {
            return Err(Error::Unauthorized);
        }
        let api = self.with_token(Zeroizing::new(saved.token.clone()));
        let current: Profile = api.get("/me").await?;
        if current.id != saved.user_id
            || current.username != saved.username
            || current.crypto_public_key.as_deref() != Some(&saved.identity.crypto_public_key)
        {
            return Err(Error::Unauthorized);
        }
        Ok((api, current))
    }

    pub fn anonymous(&self) -> Self {
        Self {
            token: None,
            jar: Arc::new(Jar::default()),
            ..self.clone()
        }
    }

    fn endpoint(&self, path: &str) -> Url {
        let mut url = self.origin.clone();
        let (path, query) = path
            .split_once('?')
            .map_or((path, None), |(path, query)| (path, Some(query)));
        url.set_path(path);
        url.set_query(query);
        url
    }

    fn request(&self, method: Method, path: &str) -> reqwest::RequestBuilder {
        let mut request = self.client.request(method, self.endpoint(path));
        if let Some(cookie) = self.jar.header() {
            request = request.header(COOKIE, cookie);
        }
        match &self.token {
            Some(token) => request.bearer_auth(token.as_str()),
            None => request,
        }
    }

    fn finish(&self, response: reqwest::Response) -> Result<reqwest::Response, Error> {
        self.jar.store_from(response.headers());
        check(response)
    }

    async fn send(&self, request: reqwest::RequestBuilder) -> Result<reqwest::Response, Error> {
        if let Some(client) = &self.socks_http {
            client.send(request, self.timeout).await
        } else {
            Ok(request.send().await?)
        }
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, Error> {
        Ok(self
            .finish(self.send(self.request(Method::GET, path)).await?)?
            .json()
            .await?)
    }

    pub async fn get_with_headers<T: DeserializeOwned>(
        &self,
        path: &str,
    ) -> Result<(T, HeaderMap), Error> {
        let response = self
            .send(self.request(Method::GET, path))
            .await
            .map_err(Error::from)?;
        let response = self.finish(response)?;
        let headers = response.headers().clone();
        Ok((response.json().await?, headers))
    }

    pub async fn get_absolute<T: DeserializeOwned>(&self, url: &str) -> Result<T, Error> {
        let response = time::timeout(Duration::from_secs(8), self.send(self.client.get(url)))
            .await
            .map_err(|_| Error::Socket)??;
        Ok(check(response)?.json().await?)
    }

    pub async fn get_bytes(&self, path: &str) -> Result<Vec<u8>, Error> {
        Ok(self
            .finish(self.send(self.request(Method::GET, path)).await?)?
            .bytes()
            .await?
            .to_vec())
    }

    pub async fn post<T: Serialize + ?Sized>(
        &self,
        path: &str,
        body: &T,
    ) -> Result<reqwest::Response, Error> {
        let response = self
            .send(self.request(Method::POST, path).json(body))
            .await?;
        self.finish(response)
    }

    pub async fn delete_body<T: Serialize + ?Sized>(
        &self,
        path: &str,
        body: &T,
    ) -> Result<(), Error> {
        let response = self
            .send(self.request(Method::DELETE, path).json(body))
            .await?;
        self.finish(response)?;
        Ok(())
    }

    pub async fn upload(
        &self,
        path: &str,
        headers: HeaderMap,
        bytes: Vec<u8>,
    ) -> Result<reqwest::Response, Error> {
        let response = self
            .send(
                self.request(Method::POST, path)
                    .headers(headers)
                    .body(bytes),
            )
            .await?;
        self.finish(response)
    }

    pub async fn delete(&self, path: &str) -> Result<(), Error> {
        let response = self.send(self.request(Method::DELETE, path)).await?;
        self.finish(response)?;
        Ok(())
    }

    pub async fn authenticate(
        mut self,
        username: String,
        password: Zeroizing<String>,
        register: bool,
        totp_code: Zeroizing<String>,
        bootstrap_code: Zeroizing<String>,
    ) -> Result<(Self, Arc<Session>, SavedSession), Error> {
        // Start authentication without any stale cookie from a reused builder.
        self.jar = Arc::new(Jar::default());
        let account: Account;
        let login = {
            let username = username.clone();
            let password = password.clone();
            tokio::task::spawn_blocking(move || {
                let secret = belka_crypto::login_secret(&username, &password)?;
                let identity = register
                    .then(|| belka_crypto::generate(&username, &password))
                    .transpose()?;
                Ok::<_, belka_crypto::Error>((secret, identity))
            })
            .await
            .map_err(|_| Error::Worker)??
        };
        if let Some(identity) = login.1.as_ref() {
            let response = self
                .send(
                    self.request(Method::POST, "/register").json(&Registration {
                        username: &username,
                        login_secret: &login.0,
                        bootstrap_code: (!bootstrap_code.is_empty())
                            .then_some(bootstrap_code.as_str()),
                        identity,
                    }),
                )
                .await?;
            if response.status() == StatusCode::FORBIDDEN {
                let text = response.text().await.unwrap_or_default();
                if let Some(message) = text.strip_prefix("bootstrap_required:") {
                    return Err(Error::BootstrapRequired(message.trim().to_owned()));
                }
                return Err(Error::Forbidden);
            }
            account = check(response)?.json().await?;
        } else {
            account = self
                .post(
                    "/login",
                    &Login {
                        username: &username,
                        login_secret: &login.0,
                        totp_code: (!totp_code.is_empty()).then_some(totp_code.as_str()),
                    },
                )
                .await?
                .json()
                .await?;
        }
        let Account {
            id,
            username,
            token,
            identity,
        } = account;
        let saved = SavedSession {
            origin: self.origin.as_str().to_owned(),
            network: Some(self.network),
            username: username.clone(),
            user_id: id,
            token,
            identity: identity.clone(),
            device_key: Vec::new(),
        };
        let session =
            tokio::task::spawn_blocking(move || Session::unlock(id, username, identity, &password))
                .await
                .map_err(|_| Error::Worker)??;
        Ok((
            self.with_token(Zeroizing::new(saved.token.clone())),
            Arc::new(session),
            saved,
        ))
    }

    pub async fn send_encrypted(
        &self, session: &Session, pins: &dyn Pins, room: i64, text: &str,
    ) -> Result<(), Error> {
        let request_id = belka_crypto::message_request_id()?;
        self.send_encrypted_with_id(session, pins, room, text, &request_id).await
    }

    pub async fn send_encrypted_with_id(
        &self, session: &Session, pins: &dyn Pins, room: i64, text: &str, request_id: &str,
    ) -> Result<(), Error> {
        self.post_encrypted(session, pins, room, text, None, request_id).await
    }

    async fn post_encrypted(
        &self, session: &Session, pins: &dyn Pins, room: i64, text: &str,
        voice: Option<i64>, request_id: &str,
    ) -> Result<(), Error> {
        for rekey in [false, true] {
            let peers: Vec<Peer> = self.get(&format!("/conversations/{room}/keys")).await?;
            let payload = session.encrypt(pins, room, text, &peers)?;
            let mut body = json!({ "payload": payload, "request_id": request_id });
            if let Some(id) = voice { body["voice_id"] = json!(id); }
            for attempt in 0..2 {
                match self.post(&format!("/conversations/{room}/messages"), &body).await {
                    Err(Error::Conflict) if !rekey => break,
                    Err(error) if attempt == 0 && (matches!(&error, Error::Request(_) | Error::Transport(_))
                        || matches!(&error, Error::Http(code) if matches!(code.as_u16(), 502 | 503 | 504))) => {
                        time::sleep(Duration::from_millis(600)).await;
                    }
                    result => return result.map(|_| ()),
                }
            }
        }
        Err(Error::Conflict)
    }

    pub async fn send_voice_note(
        &self,
        session: &Session,
        pins: &dyn Pins,
        room: i64,
        duration: u64,
        ogg: Vec<u8>,
    ) -> Result<(), Error> {
        #[derive(Deserialize)]
        struct Uploaded {
            id: i64,
        }
        let duration = duration.clamp(1, 30);
        if ogg.is_empty() || ogg.len() > 1_000_000 {
            return Err(Error::Http(StatusCode::PAYLOAD_TOO_LARGE));
        }
        // Belka 2.60+ stores voice blobs encrypted end-to-end. The key is sent
        // only inside the E2E-encrypted chat marker; the server sees ciphertext.
        let (key, packet) = belka_crypto::seal_blob("voice", &ogg)?;
        let mut headers = HeaderMap::new();
        headers.insert(
            "content-type",
            reqwest::header::HeaderValue::from_static("application/vnd.belka.encrypted"),
        );
        headers.insert(
            "x-conversation-id",
            reqwest::header::HeaderValue::from(room),
        );
        headers.insert(
            "x-duration-secs",
            reqwest::header::HeaderValue::from(duration),
        );
        let Uploaded { id } = self
            .upload("/voice-messages", headers, packet)
            .await?
            .json()
            .await?;
        let marker = Zeroizing::new(
            serde_json::to_string(&VoiceMessage {
                id,
                dur: duration,
                key: Some((*key).clone()),
                mime: Some("audio/ogg".to_owned()),
            })
            .map_err(|_| belka_crypto::Error::Encoding)?,
        );
        let sent = self
            .post_encrypted(session, pins, room, &marker, Some(id), &belka_crypto::message_request_id()?)
            .await;
        if matches!(&sent, Err(error) if !matches!(error, Error::Request(_) | Error::Transport(_)))
        {
            let _ = self.delete(&format!("/voice-messages/{id}")).await;
        }
        sent
    }

    async fn open_socket(&self, path: &str, max_bytes: usize) -> Result<Socket, Error> {
        let mut url = self.endpoint(path);
        let secure = url.scheme() == "https";
        url.set_scheme(if secure { "wss" } else { "ws" })
            .map_err(|_| Error::Endpoint)?;
        let mut request = url
            .as_str()
            .into_client_request()
            .map_err(|_| Error::Endpoint)?;
        if let Some(mut cookie) = self.jar.header() {
            cookie.set_sensitive(true);
            request.headers_mut().insert("cookie", cookie);
        } else if let Some(token) = &self.token {
            let mut cookie = HeaderValue::from_str(&format!("belka_session={}", token.as_str()))
                .map_err(|_| Error::Unauthorized)?;
            cookie.set_sensitive(true);
            request.headers_mut().insert("cookie", cookie);
        }
        let host = url
            .host_str()
            .ok_or(Error::Endpoint)?
            .trim_matches(['[', ']']);
        let target = (host, url.port_or_known_default().ok_or(Error::Endpoint)?);
        let config = WebSocketConfig::default()
            .max_message_size(Some(max_bytes))
            .max_frame_size(Some(max_bytes));
        time::timeout(self.timeout, async {
            let stream = match &self.proxy {
                Some((host, port)) => {
                    tokio_socks::tcp::Socks5Stream::connect((host.as_str(), *port), target)
                        .await
                        .map_err(|_| Error::Socket)?
                        .into_inner()
                }
                None => TcpStream::connect(target)
                    .await
                    .map_err(|_| Error::Socket)?,
            };
            stream.set_nodelay(true).map_err(|_| Error::Socket)?;
            let (socket, _) = tokio_tungstenite::client_async_tls_with_config(
                request,
                stream,
                Some(config),
                Some(Connector::Rustls(self.tls.clone())),
            )
            .await
            .map_err(|error| match error {
                tungstenite::Error::Http(res) if res.status().as_u16() == 401 => {
                    Error::Unauthorized
                }
                _ => Error::Socket,
            })?;
            Ok(socket)
        })
        .await
        .map_err(|_| Error::Socket)?
    }

    pub async fn media_socket(&self, room: i64, ticket: &str) -> Result<Socket, Error> {
        let mut socket = self
            .open_socket(&format!("/voice-media/{room}"), 56 * 1024)
            .await?;
        time::timeout(Duration::from_secs(5), async {
            socket
                .send(tungstenite::Message::text(ticket))
                .await
                .map_err(|_| Error::Socket)?;
            match socket.next().await {
                Some(Ok(tungstenite::Message::Text(text))) if text.as_str() == "ready" => Ok(()),
                _ => Err(Error::Ticket),
            }
        })
        .await
        .map_err(|_| Error::Ticket)??;
        Ok(socket)
    }
}

fn map_status(status: StatusCode) -> Result<(), Error> {
    match status {
        status if status.is_success() => Ok(()),
        StatusCode::UNAUTHORIZED => Err(Error::Unauthorized),
        StatusCode::FORBIDDEN => Err(Error::Forbidden),
        StatusCode::CONFLICT => Err(Error::Conflict),
        StatusCode::TOO_MANY_REQUESTS => Err(Error::RateLimited),
        StatusCode::PRECONDITION_REQUIRED => Err(Error::Totp),
        status => Err(Error::Http(status)),
    }
}

fn check(response: reqwest::Response) -> Result<reqwest::Response, Error> {
    map_status(response.status())?;
    Ok(response)
}

#[derive(Clone, Debug)]
pub enum Link {
    Connected,
    Disconnected,
    Expired,
}

pub enum Update {
    Link(Link),
    Event(Event),
}

pub async fn control(
    api: Api,
    mut commands: mpsc::UnboundedReceiver<Command>,
    updates: mpsc::Sender<Update>,
) {
    let mut failures = 0u64;
    loop {
        if commands.is_closed() { return; }
        if failures > 0 {
            tokio::select! {
                _ = updates.closed() => return,
                _ = time::sleep(Duration::from_millis((500u64 << failures.min(5)).min(16000))) => {}
            }
        }
        if commands.is_closed() { return; }
        let result = tokio::select! {
            _ = updates.closed() => return,
            result = api.open_socket("/ws", 2 * 1024 * 1024) => result,
        };
        match result {
            Ok(mut socket) => {
                while commands.try_recv().is_ok() {}
                if updates.send(Update::Link(Link::Connected)).await.is_err() {
                    return;
                }
                let opened = time::Instant::now();
                let mut last_packet = opened;
                // Faster dead-link detection keeps calls alive during Yggdrasil
                // route changes and flaky mobile/wireless networks.
                let mut heartbeat = time::interval(Duration::from_secs(8));
                heartbeat.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
                loop {
                    tokio::select! {
                        _ = updates.closed() => return,
                        _ = heartbeat.tick() => {
                            if last_packet.elapsed() > Duration::from_secs(30)
                                || !matches!(time::timeout(Duration::from_secs(3), socket.send(tungstenite::Message::Ping(Default::default()))).await, Ok(Ok(())))
                            {
                                break;
                            }
                        }
                        cmd = commands.recv() => {
                            let Some(cmd) = cmd else { return; };
                            let Ok(text) = serde_json::to_string(&cmd) else { continue; };
                            if !matches!(time::timeout(api.timeout, socket.send(tungstenite::Message::text(text))).await, Ok(Ok(()))) { break; }
                        }
                        msg = socket.next() => {
                            if msg.as_ref().is_some_and(Result::is_ok) { last_packet = time::Instant::now(); }
                            match msg {
                            Some(Ok(tungstenite::Message::Text(text))) => {
                                match serde_json::from_str::<Event>(&text) {
                                    Ok(Event::Unknown) => tracing::debug!(target: "belka_ws", "unknown event"),
                                    Ok(event) => {
                                        let expired = matches!(event, Event::SessionsChanged(_) | Event::SessionRevoked(_));
                                        if updates.send(Update::Event(event)).await.is_err() || expired { return; }
                                    }
                                    Err(error) => tracing::warn!(target: "belka_ws", line = error.line(), "invalid event"),
                                }
                            }
                            Some(Ok(tungstenite::Message::Ping(_))) => {
                                if !matches!(time::timeout(api.timeout, socket.flush()).await, Ok(Ok(()))) { break; }
                            }
                            Some(Ok(tungstenite::Message::Close(_))) | Some(Err(_)) | None => break,
                            _ => {}
                            }
                        }
                    }
                }
                if opened.elapsed() > Duration::from_secs(30) {
                    failures = 0;
                }
            }
            Err(Error::Unauthorized) => {
                let _ = updates.send(Update::Link(Link::Expired)).await;
                return;
            }
            Err(_) => {}
        }
        if updates
            .send(Update::Link(Link::Disconnected))
            .await
            .is_err()
        {
            return;
        }
        failures = (failures + 1).min(7);
    }
}

pub const INSTANCE_SOURCES: [&str; 4] = [
    "current",
    "belka-android",
    "belka-clearnet",
    "belka-yggdrasil",
];

pub async fn discover_sources(api: &Api) -> Vec<(&'static str, belka_protocol::Instances)> {
    use futures_util::stream::FuturesUnordered;

    let current = api.anonymous();
    let public = Api::new("https://raw.githubusercontent.com", Network::Clear, "", &[]).ok();
    let mut tasks: FuturesUnordered<_> = INSTANCE_SOURCES
        .into_iter()
        .map(|source| {
            let current = &current;
            let public = public.as_ref();
            async move {
                let (api, path) = if source == "current" {
                    (Some(current), "/instances.json".to_owned())
                } else {
                    (
                        public,
                        format!("/checklist2012/{source}/main/instances.json"),
                    )
                };
                (
                    source,
                    match api {
                        Some(api) => fetch_instance_list(api, &path).await,
                        None => None,
                    },
                )
            }
        })
        .collect();
    let deadline = time::Instant::now() + Duration::from_secs(4);
    let mut results = Vec::new();
    while let Ok(Some((source, list))) = time::timeout_at(deadline, tasks.next()).await {
        if let Some(list) = list {
            results.push((source, list));
        }
    }
    results
}

async fn fetch_instance_list(api: &Api, path: &str) -> Option<belka_protocol::Instances> {
    let mut response = check(api.send(api.request(Method::GET, path)).await.ok()?).ok()?;
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if body.len() + chunk.len() > 256 * 1024 {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&body).ok()
}

pub async fn discover(api: &Api) -> Vec<belka_protocol::Instances> {
    discover_sources(api)
        .await
        .into_iter()
        .map(|(_, list)| list)
        .collect()
}

pub async fn post_empty(api: &Api, path: &str) -> Result<(), Error> {
    api.post(path, &Value::Object(Default::default()))
        .await
        .map(|_| ())
}

pub async fn answer_voice_invite(api: &Api, event: &CallEvent, accept: bool) -> Result<(), Error> {
    // Belka 2.56 obtains the new event ID in a separate SQLite pool query.
    // The pending list has the authoritative row ID.
    let pending: Vec<CallEvent> = api.get("/call-invites").await?;
    let mut matching = pending.iter().filter(|row| {
        row.server_id == event.server_id
            && row.voice_conversation_id == event.voice_conversation_id
            && row.inviter_name == event.inviter_name
    });
    let first = matching.next().ok_or(Error::Invitation)?;
    let id = if matching.next().is_none() {
        first.invite_id
    } else {
        pending
            .iter()
            .find(|row| {
                row.invite_id == event.invite_id
                    && row.server_id == event.server_id
                    && row.voice_conversation_id == event.voice_conversation_id
                    && row.inviter_name == event.inviter_name
            })
            .and_then(|row| row.invite_id)
    }
    .ok_or(Error::Invitation)?;
    let action = if accept { "accept" } else { "decline" };
    post_empty(api, &format!("/call-invites/{id}/{action}")).await
}

pub async fn upload_file(path: std::path::PathBuf) -> Result<String, String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Invalid file name")?
        .replace(['\n', '\r'], " ");
    let metadata = tokio::fs::metadata(&path)
        .await
        .map_err(|_| "Could not read the file")?;
    if !metadata.is_file() || metadata.len() > 100 * 1024 * 1024 {
        return Err("Select a regular file of up to 100 MiB".into());
    }
    let bytes = tokio::fs::read(path)
        .await
        .map_err(|_| "Could not read the file")?;
    let size = bytes.len();
    let client = Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|_| "Could not initialize file upload")?;
    let servers: Value = client
        .get("https://api.gofile.io/servers")
        .send()
        .await
        .map_err(|_| "GoFile did not respond")?
        .error_for_status()
        .map_err(|_| "GoFile did not respond")?
        .json()
        .await
        .map_err(|_| "Invalid GoFile response")?;
    let server = servers
        .pointer("/data/servers/0/name")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        .ok_or("No GoFile server is available")?;
    let form = reqwest::multipart::Form::new().part(
        "file",
        reqwest::multipart::Part::bytes(bytes).file_name(name.clone()),
    );
    let response: Value = client
        .post(format!("https://{server}.gofile.io/contents/uploadfile"))
        .multipart(form)
        .send()
        .await
        .map_err(|_| "GoFile upload failed")?
        .error_for_status()
        .map_err(|_| "GoFile upload failed")?
        .json()
        .await
        .map_err(|_| "Invalid GoFile response")?;
    let url = response
        .pointer("/data/downloadPage")
        .and_then(Value::as_str)
        .and_then(|url| Url::parse(url).ok())
        .filter(|url| {
            url.scheme() == "https"
                && url.host_str() == Some("gofile.io")
                && url.username().is_empty()
        })
        .ok_or("No download link returned by GoFile")?;
    Ok(format!("📎 Файл: {name} ({size} B)\n{url}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_router_certificate_pins_only_the_default_ygg_instance() {
        let pinned = pinned_router_certificate().unwrap();
        let (_, cert) = x509_parser::parse_x509_certificate(pinned.as_ref()).unwrap();
        assert!(cert.subject().to_string().contains("Belka on OpenWrt"));
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let roots =
            rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let inner = WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider)
            .build()
            .unwrap();
        let verifier = PinnedRouterVerifier::new(inner).unwrap();
        let now = UnixTime::now();
        let name = ServerName::try_from(ROUTER_YGG_HOST).unwrap();
        assert!(
            verifier
                .verify_server_cert(&pinned, &[], &name, &[], now)
                .is_ok()
        );
        let other_name = ServerName::try_from("belka.example").unwrap();
        assert!(
            verifier
                .verify_server_cert(&pinned, &[], &other_name, &[], now)
                .is_err()
        );
        let rcgen::CertifiedKey { cert, .. } =
            rcgen::generate_simple_self_signed(vec![ROUTER_YGG_HOST.into()]).unwrap();
        assert!(
            verifier
                .verify_server_cert(cert.der(), &[], &name, &[], now)
                .is_err()
        );
        let expired = UnixTime::since_unix_epoch(std::time::Duration::from_secs(4_102_444_800));
        assert!(
            verifier
                .verify_server_cert(&pinned, &[], &name, &[], expired)
                .is_err()
        );
    }

    #[test]
    fn authenticated_routes_are_bound_to_origin_and_network() {
        let current = Api::new("https://example.com", Network::Ygg, "127.0.0.1:1080", &[])
            .unwrap()
            .with_token(Zeroizing::new("fixture-token".into()));
        for (origin, network) in [
            ("https://example.net", Network::Ygg),
            ("https://example.com", Network::Clear),
        ] {
            let other = Api::new(origin, network, "", &[]).unwrap();
            assert!(matches!(
                current.move_session_to(other),
                Err(Error::Endpoint)
            ));
        }
        let route = Api::new("https://example.com/", Network::Ygg, "127.0.0.1:1081", &[]).unwrap();
        let moved = current.move_session_to(route).unwrap();
        assert_eq!(moved.token.as_ref().unwrap().as_str(), "fixture-token");
        assert!(moved.anonymous().jar.header().is_none());
    }

    #[test]
    fn http_statuses_map_to_typed_errors() {
        assert!(matches!(map_status(StatusCode::OK), Ok(())));
        assert!(matches!(
            map_status(StatusCode::UNAUTHORIZED),
            Err(Error::Unauthorized)
        ));
        assert!(matches!(
            map_status(StatusCode::FORBIDDEN),
            Err(Error::Forbidden)
        ));
        assert!(matches!(
            map_status(StatusCode::CONFLICT),
            Err(Error::Conflict)
        ));
        assert!(matches!(
            map_status(StatusCode::TOO_MANY_REQUESTS),
            Err(Error::RateLimited)
        ));
        assert!(matches!(
            map_status(StatusCode::PRECONDITION_REQUIRED),
            Err(Error::Totp)
        ));
        assert!(matches!(
            map_status(StatusCode::BAD_GATEWAY),
            Err(Error::Http(StatusCode::BAD_GATEWAY))
        ));
    }

    #[test]
    fn cookie_jar_stores_and_expires_session_cookies() {
        let jar = Jar::default();
        let mut headers = HeaderMap::new();
        headers.append(
            SET_COOKIE,
            HeaderValue::from_static("belka_session=abc; Path=/; HttpOnly"),
        );
        jar.store_from(&headers);
        assert!(jar.header().is_some());
        let mut cleared = HeaderMap::new();
        cleared.append(
            SET_COOKIE,
            HeaderValue::from_static("belka_session=; Path=/"),
        );
        jar.store_from(&cleared);
        assert!(jar.header().is_none());
    }
}
