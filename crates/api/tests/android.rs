use belka_crypto::{Error, Pins, Session, open_media, seal_media};
use belka_protocol::{
    Message, Peer, ReplyMessage, VoiceMessage, WrappedIdentity,
};
use serde::Deserialize;
use serde_json::json;

struct TestPins;

impl Pins for TestPins {
    fn verify(&self, _: &str, _: &Peer) -> Result<bool, Error> {
        Ok(true)
    }
}

#[derive(Deserialize)]
struct AndroidFixture {
    id: i64,
    username: String,
    #[serde(flatten)]
    wrapped: WrappedIdentity,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fixture {
    #[serde(rename = "bob")]
    android: AndroidFixture,
    password: String,
    message: Message,
    text: String,
    media: Vec<u8>,
    media_text: String,
}

/// Wire-level Android compatibility against the shared Belka 2.56 fixture:
/// Android uses the same P-256 identity, PBKDF2/PKCS#8 wrapping, reply and
/// voice JSON markers, and the 21-byte media header with kind 3 (screen
/// audio) treated as an audio lane. This test deliberately speaks that
/// contract without using desktop-only helpers so regressions in either
/// direction are caught by the unlocked fixture identity.
#[test]
fn android_reference_message_and_screen_audio_contract() {
    let fixture: Fixture = serde_json::from_str(include_str!("../../crypto/tests/web-v2.56.json"))
        .expect("shared 2.56 fixture");
    let session = Session::unlock(
        fixture.android.id,
        fixture.android.username,
        fixture.android.wrapped,
        &fixture.password,
    )
    .expect("Android-compatible identity unlock");

    // Incoming message from the Android peer decrypts byte-exactly.
    assert_eq!(session.decrypt(&TestPins, &fixture.message).unwrap(), fixture.text);

    // Android media frames are 21-byte headers (target id, kind, IV) followed
    // by AES-GCM ciphertext; kind 3 is screen audio and must decrypt on the
    // desktop audio lane.
    let pair = session.pair_key(&TestPins, &fixture.message.sender).unwrap();
    // The Android peer seals a 21-byte header addressed to this desktop user.
    let screen_audio = b"android screen audio pcm frame";
    let frame = seal_media(
        &pair,
        fixture.message.conversation_id,
        fixture.message.sender.user_id,
        session.id,
        3,
        screen_audio,
    )
    .unwrap();
    assert_eq!(frame.len(), 21 + screen_audio.len() + 16);
    assert_eq!(&frame[..8], &session.id.to_be_bytes());
    assert_eq!(frame[8], 3);
    // The relay rewrites the first 8 bytes from the target id to the sender id
    // before forwarding the frame to the recipient.
    let mut forwarded = frame;
    forwarded[..8].copy_from_slice(&fixture.message.sender.user_id.to_be_bytes());
    let (from, kind, payload) = open_media(
        &pair,
        fixture.message.conversation_id,
        session.id,
        &forwarded,
    )
    .unwrap();
    assert_eq!((from, kind), (fixture.message.sender.user_id, 3));
    assert_eq!(payload, screen_audio);

    // The shared media fixture (kind 3) arrives from the Android sender.
    let (sender, incoming_kind, incoming) = open_media(
        &pair,
        fixture.message.conversation_id,
        session.id,
        &fixture.media,
    )
    .unwrap();
    assert_eq!((sender, incoming_kind), (fixture.message.sender.user_id, 3));
    assert_eq!(incoming, fixture.media_text.as_bytes());

    // Android sends reply markers and voice markers as the same JSON objects.
    let reply = ReplyMessage {
        belka_reply_v1: belka_protocol::Reply {
            id: fixture.message.id,
            author: "android".into(),
            text: "quoted".into(),
        },
        text: "reply from desktop".into(),
    };
    let encoded = serde_json::to_value(&reply).unwrap();
    assert!(encoded.get("belka_reply_v1").is_some());
    assert_eq!(encoded["text"], json!("reply from desktop"));
    let shape: ReplyMessage = serde_json::from_value(encoded).unwrap();
    assert_eq!(shape.belka_reply_v1.id, fixture.message.id);

    let voice: VoiceMessage = serde_json::from_value(json!({"belka-voice": 55, "dur": 7})).unwrap();
    assert_eq!(voice.id, 55);
    assert_eq!(voice.dur, 7);
}
