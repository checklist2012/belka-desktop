use belka_crypto::{Error, Pins, Session, fingerprint, login_secret, open_media};
use belka_protocol::{Message, Peer, WrappedIdentity};
use serde::Deserialize;

struct TestPins;

impl Pins for TestPins {
    fn verify(&self, _: &str, _: &Peer) -> Result<bool, Error> {
        Ok(true)
    }
}

#[derive(Deserialize)]
struct WebAccount {
    id: i64,
    username: String,
    login_secret: String,
    #[serde(flatten)]
    wrapped: WrappedIdentity,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fixture {
    bob: WebAccount,
    password: String,
    message: Message,
    text: String,
    media: Vec<u8>,
    media_text: String,
    fingerprint: String,
}

#[test]
fn decrypts_webcrypto_messages_and_media() {
    let fixture: Fixture = serde_json::from_str(include_str!("web-v2.56.json")).unwrap();
    let Fixture {
        bob,
        password,
        message,
        text,
        media,
        media_text,
        fingerprint: expected_fingerprint,
    } = fixture;
    assert_eq!(
        login_secret(&bob.username, &password).unwrap().as_str(),
        bob.login_secret
    );
    let bob = Session::unlock(bob.id, bob.username, bob.wrapped, &password).unwrap();
    assert_eq!(
        fingerprint(&message.sender.crypto_public_key).unwrap(),
        expected_fingerprint
    );
    assert_eq!(bob.decrypt(&TestPins, &message).unwrap(), text);
    let key = bob.pair_key(&TestPins, &message.sender).unwrap();
    let (sender, kind, pcm) = open_media(&key, message.conversation_id, bob.id, &media).unwrap();
    assert_eq!((sender, kind), (message.sender.user_id, 3));
    assert_eq!(pcm, media_text.as_bytes());
    assert!(matches!(
        open_media(&key, message.conversation_id + 1, bob.id, &media),
        Err(Error::Cipher)
    ));
}

#[test]
fn changed_pin_refuses_to_encrypt() {
    struct ExistingPin;
    impl Pins for ExistingPin {
        fn verify(&self, _: &str, _: &Peer) -> Result<bool, Error> {
            Ok(false)
        }
    }
    let fixture: Fixture = serde_json::from_str(include_str!("web-v2.56.json")).unwrap();
    let bob = fixture.bob;
    let session = Session::unlock(bob.id, bob.username, bob.wrapped, &fixture.password).unwrap();
    let own = Peer {
        user_id: session.id,
        username: session.username.clone(),
        crypto_public_key: session.public_key.clone(),
        avatar_emoji: String::new(),
    };
    assert!(matches!(
        session.encrypt(&ExistingPin, 73, "text", &[fixture.message.sender, own]),
        Err(Error::Pin { .. })
    ));
}
