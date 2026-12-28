use std::{io::Write, process::Stdio, time::Duration};

use belka_api::{Api, Link, Update, control, post_empty};
use belka_crypto::{Error, Pins, open_media, seal_media};
use belka_protocol::{
    CallEvent, Channel, Command, Conversation, Event, Invitation, Message, Network, Peer, Profile,
    Server, VoiceRoster,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::{sync::mpsc, time::timeout};
use tokio_tungstenite::tungstenite;
use zeroize::Zeroizing;

const PASSWORD: &str = "reference integration fixture";

struct TestPins;

impl Pins for TestPins {
    fn verify(&self, _: &str, _: &Peer) -> Result<bool, Error> {
        Ok(true)
    }
}

async fn wait<T>(
    updates: &mut mpsc::Receiver<Update>,
    match_update: impl Fn(Update) -> Option<T>,
) -> T {
    timeout(Duration::from_secs(8), async {
        loop {
            if let Some(value) =
                match_update(updates.recv().await.expect("reference socket closed"))
            {
                return value;
            }
        }
    })
    .await
    .expect("event did not arrive")
}

async fn roster(updates: &mut mpsc::Receiver<Update>, room: i64) -> VoiceRoster {
    wait(updates, |event| match event {
        Update::Event(Event::VoiceRoster(roster)) if roster.conversation_id == room => Some(roster),
        _ => None,
    })
    .await
}

async fn web_reply(endpoint: &str, room: i64, message_id: i64, text: &str) -> bool {
    let source = match std::env::var("BELKA_WEB_CRYPTO_JS") {
        Ok(source) => source,
        Err(_) if std::env::var_os("CI").is_some() => {
            panic!("BELKA_WEB_CRYPTO_JS must point to the reference crypto.js in CI")
        }
        Err(_) => return false,
    };
    let endpoint = reqwest::Url::parse(endpoint).unwrap();
    assert_eq!(endpoint.host_str(), Some("127.0.0.1"));
    let net = format!("--allow-net=127.0.0.1:{}", endpoint.port().unwrap());
    let read = format!("--allow-read={source}");
    let test = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/web-client.mjs");
    let mut child = std::process::Command::new("deno")
        .args(["run", "--quiet", &net, &read, test, &source])
        .stdin(Stdio::piped())
        .spawn()
        .expect("start the reference web crypto test");
    let payload = json!({ "origin": endpoint.as_str(), "room": room, "messageId": message_id, "text": text, "password": PASSWORD });
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.to_string().as_bytes())
        .unwrap();
    assert!(
        child.wait().unwrap().success(),
        "web client did not send a reply"
    );
    true
}

#[tokio::test]
#[ignore = "requires a fresh reference server on a loopback address"]
async fn accounts_messages_and_voice_relay() {
    let endpoint = std::env::var("BELKA_TEST_ORIGIN").expect("set BELKA_TEST_ORIGIN");
    let anonymous = Api::new(&endpoint, Network::Clear, "", &[]).unwrap();
    let make = |name: &str| {
        anonymous.clone().authenticate(
            name.to_owned(),
            Zeroizing::new(PASSWORD.into()),
            true,
            Zeroizing::default(),
            Zeroizing::new("reference-bootstrap".into()),
        )
    };
    let (alice, alice_crypto, mut saved) = make("alice").await.unwrap();
    let (bob, bob_crypto, mut bob_saved) = make("bob").await.unwrap();
    let (_, resumed) = anonymous
        .clone()
        .resume(&saved, "alice", Zeroizing::new(PASSWORD.into()))
        .await
        .unwrap();
    assert_eq!(resumed.id, alice_crypto.id);
    assert_eq!(resumed.public_key, alice_crypto.public_key);
    saved.enable_device_restore(&alice_crypto).unwrap();
    let encoded = Zeroizing::new(serde_json::to_vec(&saved).unwrap());
    let saved = serde_json::from_slice(&encoded).unwrap();
    let (_, device) = anonymous.clone().resume_device(&saved).await.unwrap();
    assert_eq!(device.id, alice_crypto.id);
    assert_eq!(device.public_key, alice_crypto.public_key);
    let wrong_origin = Api::new("http://127.0.0.1:1", Network::Clear, "", &[]).unwrap();
    assert!(matches!(wrong_origin.resume_device(&saved).await, Err(belka_api::Error::Unauthorized)));
    bob_saved.enable_device_restore(&bob_crypto).unwrap();
    assert!(alice.get::<Profile>("/me").await.unwrap().is_admin);
    assert!(!bob.get::<Profile>("/me").await.unwrap().is_admin);

    alice
        .post("/friends/requests", &json!({ "username": "bob" }))
        .await
        .unwrap();
    let requests: Vec<Value> = bob.get("/friends/requests").await.unwrap();
    let id = requests[0]["id"].as_i64().unwrap();
    post_empty(&bob, &format!("/friends/requests/{id}/accept"))
        .await
        .unwrap();
    let dm: Conversation = alice
        .post("/dm", &json!({ "username": "bob" }))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let dm = dm.id;

    let (alice_tx, alice_rx) = mpsc::unbounded_channel();
    let (mut alice_events, alice_updates) = {
        let (tx, rx) = mpsc::channel(32);
        (rx, tx)
    };
    let (bob_tx, bob_rx) = mpsc::unbounded_channel();
    let (bob_updates, mut bob_events) = mpsc::channel(32);
    tokio::spawn(control(alice.clone(), alice_rx, alice_updates));
    tokio::spawn(control(bob.clone(), bob_rx, bob_updates));
    for socket in [&mut alice_events, &mut bob_events] {
        wait(socket, |event| {
            matches!(event, Update::Link(Link::Connected)).then_some(())
        })
        .await;
    }

    let sent = "Привет, 你好, नमस्ते";
    let idempotency_key = belka_crypto::message_request_id().unwrap();
    alice.send_encrypted_with_id(&alice_crypto, &TestPins, dm, sent, &idempotency_key).await.unwrap();
    // Simulate loss of the HTTP acknowledgement. New encryption, same operation.
    alice.send_encrypted_with_id(&alice_crypto, &TestPins, dm, sent, &idempotency_key).await.unwrap();
    let message: Message = wait(&mut bob_events, |event| match event {
        Update::Event(Event::Message(message)) => Some(message),
        _ => None,
    })
    .await;
    assert_eq!(bob_crypto.decrypt(&TestPins, &message).unwrap(), sent);
    let (history, history_headers) = bob
        .get_with_headers::<Vec<Message>>(&format!("/conversations/{dm}/messages"))
        .await
        .unwrap();
    assert_eq!(history.len(), 1, "retry must not insert a duplicate");
    assert!(history.iter().any(|item| {
        item.id == message.id
            && bob_crypto.decrypt(&TestPins, item).ok().as_deref() == Some(sent)
    }));
    assert_eq!(
        history_headers
            .get("x-belka-weekly-history")
            .and_then(|v| v.to_str().ok()),
        Some("1")
    );
    assert!(
        bob.get::<Vec<Conversation>>("/conversations")
            .await
            .unwrap()
            .iter()
            .any(|c| c.id == dm && c.unread == 1)
    );
    post_empty(&bob, &format!("/conversations/{dm}/read"))
        .await
        .unwrap();
    assert!(
        bob.get::<Vec<Conversation>>("/conversations")
            .await
            .unwrap()
            .iter()
            .any(|c| c.id == dm && c.unread == 0)
    );
    if web_reply(&endpoint, dm, message.id, sent).await {
        let received = wait(&mut alice_events, |event| match event {
            Update::Event(Event::Message(message)) if message.sender.user_id == bob_crypto.id => {
                Some(message)
            }
            _ => None,
        })
        .await;
        let decrypted = alice_crypto.decrypt(&TestPins, &received).unwrap();
        let reply: belka_protocol::ReplyMessage = serde_json::from_str(&decrypted).unwrap();
        assert_eq!(reply.text, "Web Crypto reply");
        assert_eq!(reply.belka_reply_v1.id, message.id);
    }

    let clip = include_bytes!("../../../assets/notif.ogg");
    alice
        .send_voice_note(&alice_crypto, &TestPins, dm, 1, clip.to_vec())
        .await
        .unwrap();
    let received = wait(&mut bob_events, |event| match event {
        Update::Event(Event::Message(message)) if message.sender.user_id == alice_crypto.id => {
            Some(message)
        }
        _ => None,
    })
    .await;
    let cleartext = bob_crypto.decrypt(&TestPins, &received).unwrap();
    let voice: belka_protocol::VoiceMessage = serde_json::from_str(&cleartext).unwrap();
    let path = format!("/voice-messages/{}", voice.id);
    let voice_bytes = bob.get_bytes(&path).await.unwrap();
    let voice_bytes = match voice.key.as_deref() {
        Some(key) => belka_crypto::open_blob("voice", key, &voice_bytes).unwrap(),
        None => voice_bytes,
    };
    assert_eq!(voice_bytes, clip);
    post_empty(&bob, &format!("{path}/listened")).await.unwrap();
    assert!(bob.get_bytes(&path).await.is_err());

    alice_tx
        .send(Command::CallInvite {
            conversation_id: dm,
        }).unwrap();
    wait(&mut bob_events, |event| match event {
        Update::Event(Event::CallIncoming(call)) if call.conversation_id == dm => Some(()),
        _ => None,
    })
    .await;
    bob_tx
        .send(Command::CallAccept {
            conversation_id: dm,
        }).unwrap();
    wait(&mut alice_events, |event| match event {
        Update::Event(Event::CallAccepted(call)) if call.conversation_id == dm => Some(()),
        _ => None,
    })
    .await;
    let join = |conversation_id| Command::VoiceJoin {
        conversation_id,
        audio_hq: true,
        muted: false,
        deafened: false,
    };
    alice_tx.send(join(dm)).unwrap();
    let ticket = roster(&mut alice_events, dm).await.media_ticket;
    let mut alice_media = alice.media_socket(dm, &ticket).await.unwrap();
    bob_tx.send(join(dm)).unwrap();
    let bob_roster = roster(&mut bob_events, dm).await;
    assert_eq!(bob_roster.users, vec![alice_crypto.id]);
    let mut bob_media = bob
        .media_socket(dm, &bob_roster.media_ticket)
        .await
        .unwrap();
    let peers: Vec<Peer> = alice
        .get(&format!("/conversations/{dm}/keys"))
        .await
        .unwrap();
    let peer = |id| peers.iter().find(|peer| peer.user_id == id).unwrap();
    let alice_pair = alice_crypto
        .pair_key(&TestPins, peer(bob_crypto.id))
        .unwrap();
    let samples = [1_u8; 244];
    // 12 kHz transition packets are no longer part of the 2.70 relay protocol.
    let narrow = seal_media(&alice_pair, dm, alice_crypto.id, bob_crypto.id, 0, &[1;124]).unwrap();
    alice_media.send(tungstenite::Message::binary(narrow)).await.unwrap();
    let packet = seal_media(&alice_pair, dm, alice_crypto.id, bob_crypto.id, 0, &samples).unwrap();
    alice_media
        .send(tungstenite::Message::binary(packet))
        .await
        .unwrap();
    let plaintext = timeout(Duration::from_secs(4), async {
        loop {
            match bob_media.next().await.unwrap().unwrap() {
                tungstenite::Message::Binary(bytes) => break bytes,
                tungstenite::Message::Ping(_) => bob_media.flush().await.unwrap(),
                tungstenite::Message::Text(text) if text.starts_with("peers:") => continue,
                other => panic!("unexpected media frame: {other:?}"),
            }
        }
    })
    .await
    .unwrap();
    let bob_pair = bob_crypto
        .pair_key(&TestPins, peer(alice_crypto.id))
        .unwrap();
    assert_eq!(
        open_media(&bob_pair, dm, bob_crypto.id, &plaintext).unwrap(),
        (alice_crypto.id, 0, samples.to_vec())
    );
    // The acceptor's reverse direction must work as well.
    let reverse = [2_u8; 244];
    bob_media.send(tungstenite::Message::binary(
        seal_media(&bob_pair, dm, bob_crypto.id, alice_crypto.id, 0, &reverse).unwrap()
    )).await.unwrap();
    let received = timeout(Duration::from_secs(4), async {
        loop {
            match alice_media.next().await.unwrap().unwrap() {
                tungstenite::Message::Binary(bytes) => break bytes,
                tungstenite::Message::Text(text) if text.starts_with("peers:") => continue,
                tungstenite::Message::Ping(_) => alice_media.flush().await.unwrap(),
                other => panic!("unexpected media frame: {other:?}"),
            }
        }
    }).await.unwrap();
    assert_eq!(
        open_media(&alice_pair, dm, alice_crypto.id, &received).unwrap(),
        (bob_crypto.id, 0, reverse.to_vec())
    );
    alice_tx
        .send(Command::CallEnd {
            conversation_id: dm,
        }).unwrap();

    let server: Server = alice
        .post("/servers", &json!({ "name": "Test server" }))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let voice: Channel = alice
        .post(
            &format!("/servers/{}/channels", server.id),
            &json!({ "name": "Test voice", "kind": "voice" }),
        )
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    alice
        .post(
            "/call-invites",
            &json!({ "voice_conversation_id": voice.id, "to_user": bob_crypto.id }),
        )
        .await
        .unwrap();
    let invite: CallEvent = wait(&mut bob_events, |event| match event {
        Update::Event(Event::CallInvite(call)) => Some(call),
        _ => None,
    })
    .await;
    assert_eq!(invite.voice_conversation_id, Some(voice.id));
    belka_api::answer_voice_invite(&bob, &invite, true)
        .await
        .unwrap();
    assert!(
        bob.get::<Vec<Server>>("/servers")
            .await
            .unwrap()
            .iter()
            .any(|s| s.id == server.id)
    );
    bob_tx.send(join(voice.id)).unwrap();
    let accepted = roster(&mut bob_events, voice.id).await;
    bob.media_socket(voice.id, &accepted.media_ticket)
        .await
        .unwrap();

    let group: Conversation = alice
        .post("/rooms", &json!({ "name": "Test group" }))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    alice
        .post(
            &format!("/rooms/{}/members", group.id),
            &json!({ "username": "bob" }),
        )
        .await
        .unwrap();
    let invitations: Vec<Invitation> = bob.get("/room-invites").await.unwrap();
    let invitation = invitations
        .iter()
        .find(|item| item.display_name == "Test group")
        .unwrap();
    post_empty(&bob, &format!("/room-invites/{}/accept", invitation.id))
        .await
        .unwrap();
    alice
        .send_encrypted(&alice_crypto, &TestPins, group.id, "Encrypted group")
        .await
        .unwrap();
    let encrypted = wait(&mut bob_events, |event| match event {
        Update::Event(Event::Message(message)) if message.conversation_id == group.id => {
            Some(message)
        }
        _ => None,
    })
    .await;
    assert_eq!(
        bob_crypto.decrypt(&TestPins, &encrypted).unwrap(),
        "Encrypted group"
    );

    let login = belka_crypto::login_secret("bob", PASSWORD).unwrap();
    let setup: Value = bob
        .post(
            "/me/totp",
            &json!({ "action": "prepare", "login_secret": login.as_str() }),
        )
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let seed = data_encoding::BASE32_NOPAD
        .decode(setup["secret"].as_str().unwrap().as_bytes())
        .unwrap();
    let totp = totp_rs::Builder::new()
        .with_secret(totp_rs::Secret::new(seed.into_boxed_slice()))
        .build()
        .unwrap();
    let update: Value = bob
        .post(
            "/me/totp",
            &json!({ "action": "enable", "login_secret": login.as_str(),
                "code": totp.generate_current().to_string() }),
        )
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(update["totp_enabled"], true);
    // Enabling 2FA rotates the session cookie in the response. A cookie-jar
    // client keeps the rotated session instead of reusing the revoked token.
    let rotated = bob.get::<Profile>("/me").await.expect("rotated cookie session");
    assert!(rotated.totp_enabled);
    assert!(matches!(anonymous.resume_device(&bob_saved).await, Err(belka_api::Error::Unauthorized)));
}
