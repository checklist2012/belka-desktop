use belka_api::{Api, Error};
use belka_protocol::Network;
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
