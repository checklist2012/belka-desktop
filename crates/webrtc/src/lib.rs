use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use belka_protocol::{AUDIO_RATE, AUDIO_SAMPLES, Command, IceServer, IceUrls, VoiceSignal};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::{sync::mpsc, time::timeout};
use webrtc::{
    api::{
        API, APIBuilder, interceptor_registry::register_default_interceptors,
        media_engine::MediaEngine,
    },
    ice_transport::{ice_candidate::RTCIceCandidateInit, ice_server::RTCIceServer},
    interceptor::registry::Registry,
    peer_connection::{
        RTCPeerConnection,
        configuration::RTCConfiguration,
        peer_connection_state::RTCPeerConnectionState,
        sdp::{sdp_type::RTCSdpType, session_description::RTCSessionDescription},
    },
    rtp_transceiver::{
        RTCRtpTransceiverInit, rtp_codec::RTPCodecType,
        rtp_transceiver_direction::RTCRtpTransceiverDirection,
    },
    track::track_remote::TrackRemote,
};

pub struct Frame {
    pub peer: i64,
    pub received: Instant,
    pub samples: [i16; AUDIO_SAMPLES],
}

pub enum Input {
    Roster(Vec<i64>),
    Signal(VoiceSignal),
}

struct Peer {
    connection: Arc<RTCPeerConnection>,
    pending_ice: Vec<RTCIceCandidateInit>,
}

#[derive(Deserialize)]
struct Signal {
    sdp: Option<RTCSessionDescription>,
    ice: Option<RTCIceCandidateInit>,
}

struct Receiver {
    api: API,
    config: RTCConfiguration,
    room: i64,
    own_id: i64,
    outbound: mpsc::Sender<Command>,
    audio: mpsc::Sender<Frame>,
    peers: HashMap<i64, Peer>,
}

pub async fn receive(
    room: i64,
    own_id: i64,
    servers: Vec<IceServer>,
    mut inbound: mpsc::Receiver<Input>,
    outbound: mpsc::Sender<Command>,
    audio: mpsc::Sender<Frame>,
) -> webrtc::error::Result<()> {
    let mut engine = MediaEngine::default();
    engine.register_default_codecs()?;
    let registry = register_default_interceptors(Registry::new(), &mut engine)?;
    let api = APIBuilder::new()
        .with_media_engine(engine)
        .with_interceptor_registry(registry)
        .build();
    let config = RTCConfiguration {
        ice_servers: servers
            .into_iter()
            .map(|server| RTCIceServer {
                urls: match server.urls {
                    IceUrls::Single(url) => vec![url],
                    IceUrls::Multiple(urls) => urls,
                },
                username: server.username,
                credential: server.credential,
            })
            .collect(),
        ..Default::default()
    };
    let mut receiver = Receiver {
        api,
        config,
        room,
        own_id,
        outbound,
        audio,
        peers: HashMap::new(),
    };
    while let Some(input) = inbound.recv().await {
        match input {
            Input::Roster(roster) => receiver.roster(&roster).await,
            Input::Signal(signal) => {
                if let Err(_) = receiver.signal(signal).await {
                    tracing::debug!(target: "belka_rtc", room, "RTC signaling rejected; relay remains available");
                }
            }
        }
    }
    for (_, peer) in receiver.peers {
        let _ = peer.connection.close().await;
    }
    Ok(())
}

impl Receiver {
    async fn roster(&mut self, users: &[i64]) {
        let departing: Vec<_> = self
            .peers
            .keys()
            .copied()
            .filter(|id| !users.contains(id))
            .collect();
        for id in departing {
            if let Some(peer) = self.peers.remove(&id) {
                let _ = peer.connection.close().await;
            }
        }
        for &id in users {
            if id >= self.own_id {
                continue;
            }
            let replace = self.peers.get(&id).is_some_and(|p| {
                matches!(
                    p.connection.connection_state(),
                    RTCPeerConnectionState::Failed | RTCPeerConnectionState::Closed,
                )
            });
            if replace {
                if let Some(peer) = self.peers.remove(&id) {
                    let _ = peer.connection.close().await;
                }
            }
            if self.peers.contains_key(&id) {
                continue;
            }
            if let Ok(peer) = self.open(id).await {
                let connection = peer.connection.clone();
                self.peers.insert(id, peer);
                if let Ok(offer) = connection.create_offer(None).await {
                    if connection
                        .set_local_description(offer.clone())
                        .await
                        .is_ok()
                    {
                        send(&self.outbound, self.room, id, json!({ "sdp": offer }));
                    }
                }
            }
        }
    }

    async fn open(&self, id: i64) -> webrtc::error::Result<Peer> {
        let connection = Arc::new(self.api.new_peer_connection(self.config.clone()).await?);
        connection
            .add_transceiver_from_kind(
                RTPCodecType::Audio,
                Some(RTCRtpTransceiverInit {
                    direction: RTCRtpTransceiverDirection::Recvonly,
                    send_encodings: Vec::new(),
                }),
            )
            .await?;
        let room = self.room;
        let outbound = self.outbound.clone();
        connection.on_ice_candidate(Box::new(move |candidate| {
            let tx = outbound.clone();
            Box::pin(async move {
                if let Some(ice) = candidate.and_then(|candidate| candidate.to_json().ok()) {
                    send(&tx, room, id, json!({ "ice": ice }));
                }
            })
        }));
        let audio = self.audio.clone();
        connection.on_track(Box::new(move |track, _, _| {
            let audio = audio.clone();
            Box::pin(async move {
                if track.kind() == RTPCodecType::Audio
                    && track
                        .codec()
                        .capability
                        .mime_type
                        .eq_ignore_ascii_case("audio/opus")
                {
                    tokio::spawn(decode(track, id, audio));
                }
            })
        }));
        Ok(Peer {
            connection,
            pending_ice: Vec::new(),
        })
    }

    async fn signal(&mut self, message: VoiceSignal) -> webrtc::error::Result<()> {
        let from = message.from_user;
        if self.room != message.conversation_id
            || from == self.own_id
            || self.peers.len() >= 64 && !self.peers.contains_key(&from)
        {
            return Ok(());
        }
        let Some(value) = message.signal.get("rtc") else {
            return Ok(());
        };
        let Ok(signal) = serde_json::from_value::<Signal>(value.clone()) else {
            return Ok(());
        };
        if !self.peers.contains_key(&from) {
            self.peers.insert(from, self.open(from).await?);
        }
        let Some(peer) = self.peers.get_mut(&from) else {
            return Ok(());
        };
        if let Some(sdp) = signal.sdp {
            let offer = sdp.sdp_type == RTCSdpType::Offer;
            peer.connection.set_remote_description(sdp).await?;
            for candidate in peer.pending_ice.drain(..) {
                let _ = peer.connection.add_ice_candidate(candidate).await;
            }
            if offer {
                let answer = peer.connection.create_answer(None).await?;
                peer.connection
                    .set_local_description(answer.clone())
                    .await?;
                send(&self.outbound, self.room, from, json!({ "sdp": answer }));
            }
        } else if let Some(ice) = signal.ice {
            if peer.connection.remote_description().await.is_some() {
                peer.connection.add_ice_candidate(ice).await?;
            } else if peer.pending_ice.len() < 64 {
                peer.pending_ice.push(ice);
            }
        }
        Ok(())
    }
}

fn send(sender: &mpsc::Sender<Command>, room: i64, peer: i64, mut body: Value) {
    body["caps"] = json!({ "send": false, "recv": true });
    let _ = sender.try_send(Command::VoiceSignal {
        conversation_id: room,
        target_user: peer,
        signal: json!({ "rtc": body }),
    });
}

async fn decode(track: Arc<TrackRemote>, peer: i64, sink: mpsc::Sender<Frame>) {
    let Ok(mut decoder) = opus::Decoder::new(AUDIO_RATE, opus::Channels::Mono) else {
        return;
    };
    let mut output = [0; 2880];
    let mut samples = [0; AUDIO_SAMPLES];
    let mut filled = 0;
    let mut previous = None::<u16>;
    while let Ok(Ok((packet, _))) = timeout(Duration::from_secs(30), track.read_rtp()).await {
        let now = Instant::now();
        let sequence = packet.header.sequence_number;
        if let Some(last) = previous {
            let advance = sequence.wrapping_sub(last);
            if advance == 0 || advance > u16::MAX / 2 {
                continue;
            }
            if advance != 1 {
                filled = 0;
            }
        }
        previous = Some(sequence);
        let Ok(size) = decoder.decode(&packet.payload, &mut output, false) else {
            continue;
        };
        for &sample in &output[..size] {
            samples[filled] = sample;
            filled += 1;
            if filled == samples.len() {
                let _ = sink.try_send(Frame {
                    peer,
                    received: now,
                    samples,
                });
                filled = 0;
            }
        }
    }
}
