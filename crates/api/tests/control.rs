use std::time::Duration;

use belka_api::{Api, Link, Update, control};
use belka_protocol::{Event, Network};
use futures_util::SinkExt;
use serde_json::json;
use tokio::{net::TcpListener, sync::mpsc, time::timeout};
use zeroize::Zeroizing;

/// The control socket must survive an unknown event, reconnect after the
/// server closes the socket, and keep delivering events (including lag-like
/// bursts of repeated presence frames) once reconnected.
#[tokio::test]
async fn control_reconnects_after_close_and_survives_lagged_burst() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        for connection in 0..2 {
            let (stream, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
            if connection == 0 {
                socket
                    .send(tokio_tungstenite::tungstenite::Message::text(
                        json!({ "type": "future_unknown_event", "data": { "x": 1 } }).to_string(),
                    ))
                    .await
                    .unwrap();
                tokio::time::sleep(Duration::from_millis(50)).await;
                let _ = socket
                    .send(tokio_tungstenite::tungstenite::Message::Close(None))
                    .await;
            } else {
                for _ in 0..12 {
                    socket
                        .send(tokio_tungstenite::tungstenite::Message::text(
                            json!({
                                "type": "presence",
                                "data": {
                                    "user_id": 7,
                                    "online": true,
                                    "status": "online",
                                    "raw_status": "online"
                                }
                            })
                            .to_string(),
                        ))
                        .await
                        .unwrap();
                }
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
    });

    let api = Api::new(&format!("http://{address}"), Network::Clear, "", &[])
        .unwrap()
        .with_token(Zeroizing::new("test-session".into()));
    let (_commands, commands_rx) = mpsc::unbounded_channel();
    let (updates_tx, mut updates_rx) = mpsc::channel(64);
    let worker = tokio::spawn(control(api, commands_rx, updates_tx));

    let mut connections = 0;
    let mut presences = 0;
    timeout(Duration::from_secs(10), async {
        while connections < 2 || presences < 12 {
            match updates_rx.recv().await.expect("control updates closed") {
                Update::Link(Link::Connected) => connections += 1,
                Update::Event(Event::Presence(presence)) if presence.user_id == 7 => {
                    presences += 1
                }
                _ => {}
            }
        }
    })
    .await
    .expect("control socket did not reconnect and deliver events");
    worker.abort();
    server.abort();
}
