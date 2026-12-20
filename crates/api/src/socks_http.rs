use std::io;

use futures_util::StreamExt;
use http::{Request, Response, Uri};
use http_body_util::{BodyExt, StreamBody};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::{
    client::legacy::{
        Client,
        connect::{HttpConnector, proxy::SocksV5},
    },
    rt::TokioExecutor,
};
use reqwest::{Body, RequestBuilder, ResponseBuilderExt};
use tokio::time::{self, Duration, Instant};

use crate::Error;

#[derive(Clone)]
pub(super) struct SocksHttp(Client<HttpsConnector<SocksV5<HttpConnector>>, Body>);

impl SocksHttp {
    pub(super) fn new(proxy: &url::Url, tls: rustls::ClientConfig) -> Result<Self, Error> {
        let authority = &proxy[url::Position::BeforeHost..url::Position::AfterPort];
        let proxy: Uri = format!("http://{authority}")
            .parse()
            .map_err(|_| Error::Proxy)?;
        let https = HttpsConnectorBuilder::new()
            .with_tls_config(tls)
            .https_only()
            .enable_http1()
            .wrap_connector(SocksV5::new(proxy, HttpConnector::new()));
        Ok(Self(Client::builder(TokioExecutor::new()).build(https)))
    }

    pub(super) async fn send(
        &self,
        builder: RequestBuilder,
        timeout: Duration,
    ) -> Result<reqwest::Response, Error> {
        let request = builder.build()?;
        let url = request.url().clone();
        let request: Request<Body> = request.try_into()?;
        let deadline = Instant::now() + timeout;
        let timed_out = || io::Error::new(io::ErrorKind::TimedOut, "HTTP request timed out");
        let response = time::timeout_at(deadline, self.0.request(request))
            .await
            .map_err(|_| Error::Transport(Box::new(timed_out())))?
            .map_err(|error| Error::Transport(Box::new(error)))?;
        let (parts, body) = response.into_parts();
        let body =
            futures_util::stream::unfold(Some(body.into_data_stream()), move |state| async move {
                let mut stream = state?;
                match time::timeout_at(deadline, stream.next()).await {
                    Ok(Some(chunk)) => Some((chunk.map_err(io::Error::other), Some(stream))),
                    Ok(None) => None,
                    Err(_) => Some((Err(timed_out()), None)),
                }
            });
        let mut response = Response::builder()
            .status(parts.status)
            .version(parts.version)
            .url(url);
        *response.headers_mut().ok_or(Error::Endpoint)? = parts.headers;
        let body = StreamBody::new(body.map(|chunk| chunk.map(http_body::Frame::data)));
        Ok(response
            .body(Body::wrap(body))
            .map_err(|error| Error::Transport(Box::new(error)))?
            .into())
    }
}
