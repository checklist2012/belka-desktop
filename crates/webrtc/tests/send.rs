use std::{sync::Arc, time::Duration};

use belka_protocol::Command;
use belka_webrtc::{Input, LocalAudio};
use serde_json::json;
use tokio::{
    sync::{broadcast, mpsc},
    time::{interval, timeout},
};
use webrtc::{
    api::{
        APIBuilder, interceptor_registry::register_default_interceptors, media_engine::MediaEngine,
    },
    ice_transport::ice_candidate::RTCIceCandidateInit,
    interceptor::registry::Registry,
    peer_connection::{
        configuration::RTCConfiguration, sdp::sdp_type::RTCSdpType,
        sdp::session_description::RTCSessionDescription,
    },
};

#[tokio::test]
async fn send_receive_advertises_send_caps_and_transmits_local_audio() {
    let mut engine = MediaEngine::default();
    engine.register_default_codecs().unwrap();
    let registry = register_default_interceptors(Registry::new(), &mut engine).unwrap();
    let api = APIBuilder::new()
        .with_media_engine(engine)
        .with_interceptor_registry(registry)
        .build();
    let remote = Arc::new(
        api.new_peer_connection(RTCConfiguration::default())
            .await
            .unwrap(),
    );

    let (to_rtc, inbound) = mpsc::unbounded_channel();
    let (outbound, mut from_rtc) = mpsc::unbounded_channel();
    let (decoded, mut frames) = mpsc::channel(16);
    let (local_tx, local_rx) = broadcast::channel::<[i16; 480]>(8);
    let enabled = Arc::new(|| true) as Arc<dyn Fn() -> bool + Send + Sync>;

    let session = tokio::spawn(belka_webrtc::send_receive(
        9,
        2,
        Vec::new(),
        inbound,
        outbound,
        decoded,
        LocalAudio {
            samples: local_rx,
            enabled,
        },
    ));

    // Own id 2 is the deterministic offerer for peer 1.
    to_rtc.send(Input::Roster(vec![1, 2])).unwrap();

    let (track_tx, mut track_rx) = mpsc::channel(4);
    remote.on_track(Box::new(move |track, _, _| {
        let tx = track_tx.clone();
        Box::pin(async move {
            let _ = tx.send(track).await;
        })
    }));
    let remote_ice = to_rtc.clone();
    remote.on_ice_candidate(Box::new(move |candidate| {
        let tx = remote_ice.clone();
        Box::pin(async move {
            if let Some(ice) = candidate.and_then(|candidate| candidate.to_json().ok()) {
                let _ = tx.send(Input::Signal(belka_protocol::VoiceSignal {
                    conversation_id: 9,
                    from_user: 1,
                    target_user: Some(2),
                    signal: json!({ "rtc": { "ice": ice, "caps": { "send": true, "recv": true } } }),
                }));
            }
        })
    }));

    let tone = tokio::spawn(async move {
        let mut clock = interval(Duration::from_millis(20));
        let samples: [i16; 480] =
            std::array::from_fn(|i| (((i as f32 * 0.11).sin()) * 5000.0) as i16);
        loop {
            clock.tick().await;
            let _ = local_tx.send(samples);
        }
    });

    let mut pending_ice = Vec::new();
    let mut answered = false;
    let mut saw_send_cap = false;
    timeout(Duration::from_secs(25), async {
        loop {
            tokio::select! {
                Some(Command::VoiceSignal { conversation_id, target_user, signal }) = from_rtc.recv() => {
                    assert_eq!((conversation_id, target_user), (9, 1));
                    let rtc = &signal["rtc"];
                    assert_eq!(rtc["caps"], json!({ "send": true, "recv": true }));
                    saw_send_cap = true;
                    if let Some(value) = rtc.get("sdp") {
                        let sdp: RTCSessionDescription = serde_json::from_value(value.clone()).unwrap();
                        assert_eq!(sdp.sdp_type, RTCSdpType::Offer);
                        assert!(!sdp.sdp.contains("a=recvonly"));
                        assert!(sdp.sdp.contains("a=sendrecv"));
                        assert!(sdp.sdp.contains("opus/48000/2"));
                        remote.set_remote_description(sdp).await.unwrap();
                        for ice in pending_ice.drain(..) {
                            let _ = remote.add_ice_candidate(ice).await;
                        }
                        let answer = remote.create_answer(None).await.unwrap();
                        remote.set_local_description(answer.clone()).await.unwrap();
                        answered = true;
                        to_rtc
                            .send(Input::Signal(belka_protocol::VoiceSignal {
                                conversation_id: 9,
                                from_user: 1,
                                target_user: Some(2),
                                signal: json!({ "rtc": { "sdp": answer, "caps": { "send": true, "recv": true } } }),
                            }))
                            .unwrap();
                    } else if let Some(value) = rtc.get("ice") {
                        let ice: RTCIceCandidateInit = serde_json::from_value(value.clone()).unwrap();
                        if answered {
                            let _ = remote.add_ice_candidate(ice).await;
                        } else {
                            pending_ice.push(ice);
                        }
                    }
                }
                Some(frame) = frames.recv() => {
                    assert_eq!(frame.peer, 1);
                }
                _ = tokio::time::sleep(Duration::from_millis(50)), if answered => {
                    if saw_send_cap && answered {
                        break;
                    }
                }
            }
        }
    })
    .await
    .expect("signalling timed out");
    assert!(saw_send_cap);

    let track = timeout(Duration::from_secs(25), track_rx.recv())
        .await
        .expect("remote track timed out")
        .expect("remote track channel closed");
    let mut decoder = opus::Decoder::new(24_000, opus::Channels::Mono).unwrap();
    let mut pcm = [0i16; 2880];
    let mut heard_tone = false;
    timeout(Duration::from_secs(15), async {
        loop {
            let Ok(Ok((packet, _))) =
                tokio::time::timeout(Duration::from_secs(2), track.read_rtp()).await
            else {
                break;
            };
            if let Ok(size) = decoder.decode(&packet.payload, &mut pcm, false) {
                if pcm[..size].iter().any(|sample| sample.unsigned_abs() > 100) {
                    heard_tone = true;
                    break;
                }
            }
        }
    })
    .await
    .expect("RTP read timed out");
    assert!(
        heard_tone,
        "remote peer did not receive encoded local audio"
    );

    tone.abort();
    let _ = remote.close().await;
    drop(to_rtc);
    let _ = timeout(Duration::from_secs(5), session).await;
}
