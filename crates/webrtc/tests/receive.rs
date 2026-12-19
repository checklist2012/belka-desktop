use std::{sync::Arc, time::Duration};

use belka_protocol::{Command, VoiceSignal};
use belka_webrtc::Input;
use serde_json::{Value, json};
use tokio::{
    sync::mpsc,
    time::{interval, timeout},
};
use webrtc::{
    api::{
        APIBuilder, interceptor_registry::register_default_interceptors, media_engine::MediaEngine,
    },
    ice_transport::ice_candidate::RTCIceCandidateInit,
    interceptor::registry::Registry,
    media::Sample,
    peer_connection::{
        configuration::RTCConfiguration, sdp::session_description::RTCSessionDescription,
    },
    rtp_transceiver::rtp_codec::RTCRtpCodecCapability,
    track::track_local::track_local_static_sample::TrackLocalStaticSample,
};

#[tokio::test]
async fn negotiates_receive_only_and_decodes_audio() {
    let mut engine = MediaEngine::default();
    engine.register_default_codecs().unwrap();
    let registry = register_default_interceptors(Registry::new(), &mut engine).unwrap();
    let api = APIBuilder::new()
        .with_media_engine(engine)
        .with_interceptor_registry(registry)
        .build();
    let sender = Arc::new(
        api.new_peer_connection(RTCConfiguration::default())
            .await
            .unwrap(),
    );
    let track = Arc::new(TrackLocalStaticSample::new(
        RTCRtpCodecCapability {
            mime_type: "audio/opus".into(),
            clock_rate: 48000,
            channels: 2,
            ..Default::default()
        },
        "audio".into(),
        "fixture".into(),
    ));
    sender.add_track(track.clone()).await.unwrap();

    let (to_receiver, inbound) = mpsc::unbounded_channel();
    let (outbound, mut to_sender) = mpsc::unbounded_channel();
    let (audio, mut frames) = mpsc::channel(16);
    let receive = tokio::spawn(belka_webrtc::receive(
        5,
        1,
        Vec::new(),
        inbound,
        outbound,
        audio,
    ));
    let send = |body: Value| {
        Input::Signal(VoiceSignal {
            conversation_id: 5,
            from_user: 2,
            target_user: None,
            signal: json!({ "rtc": body }),
        })
    };
    let signal = to_receiver.clone();
    sender.on_ice_candidate(Box::new(move |candidate| {
        let signal = signal.clone();
        Box::pin(async move {
            if let Some(ice) = candidate.and_then(|candidate| candidate.to_json().ok()) {
                let _ = signal.send(send(json!({ "ice": ice })));
            }
        })
    }));
    let offer = sender.create_offer(None).await.unwrap();
    sender.set_local_description(offer.clone()).await.unwrap();
    to_receiver
        .send(send(json!({ "sdp": offer })))
        .unwrap();

    let generator = tokio::spawn(async move {
        let mut opus =
            opus::Encoder::new(24_000, opus::Channels::Mono, opus::Application::Voip).unwrap();
        let mut clock = interval(Duration::from_millis(20));
        let tone: Vec<i16> = (0..480)
            .map(|i| (((i as f32 * 0.15).sin()) * 4000.0) as i16)
            .collect();
        loop {
            clock.tick().await;
            let mut output = [0; 1024];
            let n = opus.encode(&tone, &mut output).unwrap();
            track
                .write_sample(&Sample {
                    data: output[..n].to_vec().into(),
                    duration: Duration::from_millis(20),
                    ..Default::default()
                })
                .await
                .unwrap();
        }
    });

    timeout(Duration::from_secs(12), async {
        let mut pending = Vec::new();
        loop {
            tokio::select! {
                Some(Command::VoiceSignal { conversation_id, target_user, signal }) = to_sender.recv() => {
                    assert_eq!((conversation_id, target_user), (5, 2));
                    let rtc = &signal["rtc"];
                    assert_eq!(rtc["caps"], json!({ "send": false, "recv": true }));
                    if let Some(value) = rtc.get("sdp") {
                        let sdp: RTCSessionDescription = serde_json::from_value(value.clone()).unwrap();
                        assert!(sdp.sdp.contains("a=recvonly"));
                        sender.set_remote_description(sdp).await.unwrap();
                        for ice in pending.drain(..) { sender.add_ice_candidate(ice).await.unwrap(); }
                    } else if let Some(value) = rtc.get("ice") {
                        let ice: RTCIceCandidateInit = serde_json::from_value(value.clone()).unwrap();
                        if sender.remote_description().await.is_some() {
                            sender.add_ice_candidate(ice).await.unwrap();
                        } else { pending.push(ice); }
                    }
                }
                Some(frame) = frames.recv() => {
                    assert_eq!(frame.peer, 2);
                    if frame.samples.iter().any(|sample| sample.unsigned_abs() > 100) { break; }
                }
            }
        }
    }).await.expect("WebRTC did not deliver audio");
    generator.abort();
    sender.close().await.unwrap();
    drop(sender);
    drop(to_receiver);
    receive.await.unwrap().unwrap();
}
