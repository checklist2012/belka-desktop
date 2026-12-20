use belka_api::{Api, Error};
use belka_protocol::Network;
use std::{net::Ipv6Addr, sync::Arc};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use tokio_rustls::TlsAcceptor;
use zeroize::Zeroizing;

#[test]
fn session_can_move_between_proxies_at_the_same_origin_only() {
    let origin = "https://belka.example";
    let active = Api::new(origin, Network::Ygg, "127.0.0.1:1080", &[])
        .unwrap()
        .with_token(Zeroizing::new("test-fixture".into()));
    let alternate = Api::new(origin, Network::Ygg, "127.0.0.1:1081", &[]).unwrap();
    assert!(!active.same_proxy_as(&alternate));
    assert_eq!(
        active.move_session_to(alternate).unwrap().origin(),
        active.origin()
    );

    let other_instance =
        Api::new("https://other.example", Network::Ygg, "127.0.0.1:1081", &[]).unwrap();
    assert!(matches!(
        active.move_session_to(other_instance),
        Err(Error::Endpoint)
    ));
}

#[tokio::test]
async fn ipv6_over_socks_verifies_the_instance_address_and_ca() {
    let target: Ipv6Addr = "200::1234".parse().unwrap();
    let other: Ipv6Addr = "200::5678".parse().unwrap();
    let rcgen::CertifiedKey { cert, key_pair } =
        rcgen::generate_simple_self_signed(vec![target.to_string()]).unwrap();
    let tls = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(vec![cert.der().clone()], key_pair.serialize_der().try_into().unwrap())
    .unwrap();
    let acceptor = TlsAcceptor::from(Arc::new(tls));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let proxy = listener.local_addr().unwrap().to_string();
    let server = tokio::spawn(async move {
        for expected in [target, other, target] {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut hello = [0; 3];
            stream.read_exact(&mut hello).await.unwrap();
            assert_eq!(hello, [5, 1, 0]);
            stream.write_all(&[5, 0]).await.unwrap();
            let mut request = [0; 22];
            stream.read_exact(&mut request).await.unwrap();
            assert_eq!(&request[..4], &[5, 1, 0, 4]);
            assert_eq!(&request[4..20], &expected.octets());
            assert_eq!(&request[20..], &8443_u16.to_be_bytes());
            stream.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 0]).await.unwrap();
            let Ok(mut tls) = acceptor.accept(stream).await else { continue };
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") && request.len() < 2048 {
                request.push(tls.read_u8().await.unwrap());
            }
            assert!(request.starts_with(b"GET /stats HTTP/1.1\r\n"));
            tls.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\n\r\n{\"users\":0}")
                .await.unwrap();
            tls.shutdown().await.unwrap();
        }
    });

    let ca = cert.pem();
    for (ip, ca) in [(target, &[][..]), (other, ca.as_bytes())] {
        let transport = Api::new(&format!("https://[{ip}]:8443"), Network::Ygg, &proxy, ca).unwrap();
        let error = transport.get::<serde_json::Value>("/stats").await.unwrap_err();
        assert!(error.is_tls_verification_failure(), "{error:?}");
    }
    let transport = Api::new(&format!("https://[{target}]:8443"), Network::Ygg, &proxy, ca.as_bytes()).unwrap();
    assert_eq!(transport.get::<serde_json::Value>("/stats").await.unwrap()["users"], 0);
    server.await.unwrap();
}
