use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use belka_protocol::{AUDIO_RATE, AUDIO_SAMPLES, Command, IceServer, IceUrls, VoiceSignal};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::{
    sync::{broadcast, mpsc},
    task::JoinHandle,
    time::{self, timeout},
};
use webrtc::{
    api::{
        API, APIBuilder, interceptor_registry::register_default_interceptors,
        media_engine::MediaEngine,
    },
    ice_transport::{ice_candidate::RTCIceCandidateInit, ice_server::RTCIceServer},
    interceptor::registry::Registry,
    media::Sample,
    peer_connection::{
        RTCPeerConnection,
        configuration::RTCConfiguration,
        offer_answer_options::RTCOfferOptions,
        peer_connection_state::RTCPeerConnectionState,
        sdp::{sdp_type::RTCSdpType, session_description::RTCSessionDescription},
    },
    rtp_transceiver::rtp_codec::RTCRtpCodecCapability,
    rtp_transceiver::{
        RTCRtpTransceiverInit, rtp_codec::RTPCodecType,
        rtp_transceiver_direction::RTCRtpTransceiverDirection,
    },
    track::{
        track_local::track_local_static_sample::TrackLocalStaticSample, track_remote::TrackRemote,
    },
};

const OFFER_WATCHDOG: Duration = Duration::from_secs(5);
const DISCONNECT_GRACE: Duration = Duration::from_secs(5);

pub struct Frame {
    pub peer: i64,
    pub received: Instant,
    pub samples: [i16; AUDIO_SAMPLES],
}

/// Local microphone frames and an enabled predicate (mute/deafen/PTT gate).
pub struct LocalAudio {
    pub samples: broadcast::Receiver<[i16; AUDIO_SAMPLES]>,
    pub enabled: Arc<dyn Fn() -> bool + Send + Sync>,
}

pub enum Input {
    Roster(Vec<i64>),
    Signal(VoiceSignal),
}

struct Peer {
    connection: Arc<RTCPeerConnection>,
    pending_ice: Vec<RTCIceCandidateInit>,
    decode_tasks: Arc<Mutex<Vec<JoinHandle<()>>>>,
    offerer: bool,
    offer_sent: Option<Instant>,
    unhealthy_since: Option<Instant>,
}

fn abort_tasks(tasks: &Arc<Mutex<Vec<JoinHandle<()>>>>) {
    if let Ok(mut tasks) = tasks.lock() {
        for task in tasks.drain(..) {
            task.abort();
        }
    }
}

async fn close_peer(peer: Peer) {
    abort_tasks(&peer.decode_tasks);
    let _ = peer.connection.close().await;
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
    outbound: mpsc::UnboundedSender<Command>,
    audio: mpsc::Sender<Frame>,
    local: Option<LocalAudio>,
    peers: HashMap<i64, Peer>,
    roster: Vec<i64>,
}

/// Receive-only WebRTC audio (kept for compatibility and Android-style peers).
pub async fn receive(
    room: i64,
    own_id: i64,
    servers: Vec<IceServer>,
    inbound: mpsc::UnboundedReceiver<Input>,
    outbound: mpsc::UnboundedSender<Command>,
    audio: mpsc::Sender<Frame>,
) -> webrtc::error::Result<()> {
    run(room, own_id, servers, inbound, outbound, audio, None).await
}

/// Bidirectional WebRTC audio: sends local microphone audio over RTP and
/// decodes remote audio. `local.enabled()` gates transmission (mute, deafen,
/// moderator mute, push-to-talk).
#[allow(clippy::too_many_arguments)]
pub async fn send_receive(
    room: i64,
    own_id: i64,
    servers: Vec<IceServer>,
    inbound: mpsc::UnboundedReceiver<Input>,
    outbound: mpsc::UnboundedSender<Command>,
    audio: mpsc::Sender<Frame>,
    local: LocalAudio,
) -> webrtc::error::Result<()> {
    run(room, own_id, servers, inbound, outbound, audio, Some(local)).await
}

#[allow(clippy::too_many_arguments)]
async fn run(
    room: i64,
    own_id: i64,
    servers: Vec<IceServer>,
    mut inbound: mpsc::UnboundedReceiver<Input>,
    outbound: mpsc::UnboundedSender<Command>,
    audio: mpsc::Sender<Frame>,
    local: Option<LocalAudio>,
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
        local,
        peers: HashMap::new(),
        roster: Vec::new(),
    };
    let mut watchdog = time::interval(Duration::from_secs(1));
    watchdog.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            input = inbound.recv() => match input {
                Some(Input::Roster(roster)) => receiver.roster(&roster).await,
                Some(Input::Signal(signal)) => {
                    if let Err(error) = receiver.signal(signal).await {
                        tracing::warn!(target: "belka_rtc", room, %error, "RTC signaling rejected; relay remains available");
                    }
                }
                None => break,
            },
            _ = watchdog.tick() => receiver.watchdog().await,
        }
    }
    for (_, peer) in receiver.peers.drain() {
        close_peer(peer).await;
    }
    Ok(())
}

impl Receiver {
    async fn roster(&mut self, users: &[i64]) {
        self.roster = users.to_vec();
        let departing: Vec<_> = self
            .peers
            .keys()
            .copied()
            .filter(|id| !users.contains(id))
            .collect();
        for id in departing {
            if let Some(peer) = self.peers.remove(&id) {
                close_peer(peer).await;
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
                    close_peer(peer).await;
                }
            }
            if self.peers.contains_key(&id) {
                continue;
            }
            if self.open_peer(id).await.is_ok() {
                self.offer(id, false).await;
            }
        }
    }

    async fn open_peer(&mut self, id: i64) -> webrtc::error::Result<()> {
        if self.peers.len() >= 64 && !self.peers.contains_key(&id) {
            return Ok(());
        }
        let peer = self.open(id).await?;
        self.peers.insert(id, peer);
        Ok(())
    }

    async fn offer(&mut self, id: i64, restart: bool) {
        let Some(peer) = self.peers.get_mut(&id) else {
            return;
        };
        if peer.connection.connection_state() == RTCPeerConnectionState::Closed {
            return;
        }
        let options = restart.then_some(RTCOfferOptions {
            ice_restart: true,
            ..Default::default()
        });
        let Ok(offer) = peer.connection.create_offer(options).await else {
            return;
        };
        if peer
            .connection
            .set_local_description(offer.clone())
            .await
            .is_err()
        {
            return;
        }
        peer.offer_sent = Some(Instant::now());
        peer.unhealthy_since = None;
        self.send(id, json!({ "sdp": offer }));
    }

    async fn watchdog(&mut self) {
        let roster = self.roster.clone();
        for id in roster {
            if id == self.own_id {
                continue;
            }
            let Some((state, unhealthy_since, offerer, offer_sent)) =
                self.peers.get(&id).map(|peer| {
                    (
                        peer.connection.connection_state(),
                        peer.unhealthy_since,
                        peer.offerer,
                        peer.offer_sent,
                    )
                })
            else {
                if id < self.own_id && self.open_peer(id).await.is_ok() {
                    self.offer(id, false).await;
                }
                continue;
            };
            match state {
                RTCPeerConnectionState::Connected => {
                    if let Some(peer) = self.peers.get_mut(&id) {
                        peer.unhealthy_since = None;
                        peer.offer_sent = None;
                    }
                }
                RTCPeerConnectionState::Failed | RTCPeerConnectionState::Closed => {
                    if let Some(peer) = self.peers.remove(&id) {
                        close_peer(peer).await;
                    }
                }
                RTCPeerConnectionState::Disconnected => {
                    let now = Instant::now();
                    let since = unhealthy_since.unwrap_or(now);
                    let should_restart = now.duration_since(since) >= DISCONNECT_GRACE
                        && (offerer || id < self.own_id);
                    if let Some(peer) = self.peers.get_mut(&id) {
                        peer.unhealthy_since.get_or_insert(now);
                    }
                    if should_restart {
                        self.offer(id, true).await;
                    }
                }
                _ => {
                    let now = Instant::now();
                    let due = offer_sent
                        .is_some_and(|sent| now.duration_since(sent) >= OFFER_WATCHDOG)
                        && (offerer || id < self.own_id);
                    if due {
                        self.offer(id, true).await;
                    }
                }
            }
        }
    }

    async fn open(&self, id: i64) -> webrtc::error::Result<Peer> {
        let connection = Arc::new(self.api.new_peer_connection(self.config.clone()).await?);
        let encode_task = if let Some(local) = &self.local {
            // A local audio track gives us a sendrecv audio transceiver; the
            // remote answerer receives the mirrored stream and its own audio
            // arrives on the mirrored receiver.
            let track = Arc::new(TrackLocalStaticSample::new(
                microphone_codec(),
                "belka-audio".into(),
                format!("peer-{id}"),
            ));
            let sender = connection.add_track(track.clone()).await?;
            // Drain RTCP for the lifetime of the sender (reports/NACK).
            let rtcp_task = tokio::spawn(async move {
                let mut buffer = [0u8; 1500];
                while sender.read(&mut buffer).await.is_ok() {}
            });
            Some((
                rtcp_task,
                tokio::spawn(encode(
                    track,
                    local.samples.resubscribe(),
                    local.enabled.clone(),
                )),
            ))
        } else {
            connection
                .add_transceiver_from_kind(
                    RTPCodecType::Audio,
                    Some(RTCRtpTransceiverInit {
                        direction: RTCRtpTransceiverDirection::Recvonly,
                        send_encodings: Vec::new(),
                    }),
                )
                .await?;
            None
        };
        let room = self.room;
        let outbound = self.outbound.clone();
        let can_send = self.local.is_some();
        connection.on_ice_candidate(Box::new(move |candidate| {
            let tx = outbound.clone();
            Box::pin(async move {
                if let Some(ice) = candidate.and_then(|candidate| candidate.to_json().ok()) {
                    send_signal(&tx, room, id, can_send, json!({ "ice": ice }));
                }
            })
        }));
        let audio = self.audio.clone();
        let decode_tasks = Arc::new(Mutex::new(Vec::new()));
        if let Some((rtcp_task, handle)) = encode_task {
            if let Ok(mut tasks) = decode_tasks.lock() {
                tasks.push(rtcp_task);
                tasks.push(handle);
            }
        }
        let track_tasks = decode_tasks.clone();
        connection.on_track(Box::new(move |track, _, _| {
            let audio = audio.clone();
            let tasks = track_tasks.clone();
            Box::pin(async move {
                if track.kind() == RTPCodecType::Audio
                    && track
                        .codec()
                        .capability
                        .mime_type
                        .eq_ignore_ascii_case("audio/opus")
                {
                    let handle = tokio::spawn(decode(track, id, audio));
                    if let Ok(mut tasks) = tasks.lock() {
                        tasks.push(handle);
                    }
                }
            })
        }));
        Ok(Peer {
            connection,
            pending_ice: Vec::new(),
            decode_tasks,
            offerer: self.own_id > id,
            offer_sent: None,
            unhealthy_since: None,
        })
    }

    fn send(&self, peer: i64, mut body: Value) {
        body["caps"] = json!({ "send": self.local.is_some(), "recv": true });
        send_signal(&self.outbound, self.room, peer, self.local.is_some(), body);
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
        let closed = self.peers.get(&from).is_some_and(|peer| {
            matches!(
                peer.connection.connection_state(),
                RTCPeerConnectionState::Failed | RTCPeerConnectionState::Closed
            )
        });
        if closed {
            if let Some(peer) = self.peers.remove(&from) {
                close_peer(peer).await;
            }
        }
        if !self.peers.contains_key(&from) {
            self.open_peer(from).await?;
        }
        let Some(peer) = self.peers.get_mut(&from) else {
            return Ok(());
        };
        if let Some(sdp) = signal.sdp {
            let offer = sdp.sdp_type == RTCSdpType::Offer;
            peer.connection.set_remote_description(sdp).await?;
            peer.unhealthy_since = None;
            if offer {
                peer.offer_sent = None;
            }
            for candidate in peer.pending_ice.drain(..) {
                let _ = peer.connection.add_ice_candidate(candidate).await;
            }
            if offer {
                let answer = peer.connection.create_answer(None).await?;
                peer.connection
                    .set_local_description(answer.clone())
                    .await?;
                self.send(from, json!({ "sdp": answer }));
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

/// RFC 7587 describes Opus as opus/48000/2 even for mono microphone frames.
fn microphone_codec() -> RTCRtpCodecCapability {
    RTCRtpCodecCapability {
        mime_type: "audio/opus".into(),
        clock_rate: 48_000,
        channels: 2,
        sdp_fmtp_line: "minptime=10;useinbandfec=1".into(),
        ..Default::default()
    }
}

fn send_signal(
    sender: &mpsc::UnboundedSender<Command>,
    room: i64,
    peer: i64,
    can_send: bool,
    mut body: Value,
) {
    body["caps"] = json!({ "send": can_send, "recv": true });
    let _ = sender.send(Command::VoiceSignal {
        conversation_id: room,
        target_user: peer,
        signal: json!({ "rtc": body }),
    });
}

/// Encodes local microphone PCM into 20 ms Opus RTP samples. When the local
/// gate is closed (muted, deafened, moderator-muted, or push-to-talk released)
/// silence is sent so remote jitter buffers stay primed without leaking audio.
async fn encode(
    track: Arc<TrackLocalStaticSample>,
    mut source: broadcast::Receiver<[i16; AUDIO_SAMPLES]>,
    enabled: Arc<dyn Fn() -> bool + Send + Sync>,
) {
    let Ok(mut encoder) =
        opus::Encoder::new(AUDIO_RATE, opus::Channels::Mono, opus::Application::Voip)
    else {
        return;
    };
    let mut output = [0u8; 1024];
    loop {
        // Capture provides a 20 ms frame clock. A second independent timer
        // drifts against the device and periodically drops/repeats samples.
        let mut pcm = match source.recv().await {
            Ok(frame) => frame,
            Err(broadcast::error::RecvError::Lagged(_)) => continue,
            Err(broadcast::error::RecvError::Closed) => return,
        };
        if !enabled() {
            pcm.fill(0);
        }
        let Ok(size) = encoder.encode(&pcm, &mut output) else {
            continue;
        };
        if track
            .write_sample(&Sample {
                data: output[..size].to_vec().into(),
                duration: Duration::from_millis(20),
                ..Default::default()
            })
            .await
            .is_err()
        {
            return;
        }
    }
}

async fn decode(track: Arc<TrackRemote>, peer: i64, sink: mpsc::Sender<Frame>) {
    let Ok(mut decoder) = opus::Decoder::new(AUDIO_RATE, opus::Channels::Mono) else {
        return;
    };
    let mut output = [0; 2880];
    let mut samples = [0; AUDIO_SAMPLES];
    let mut filled = 0;
    let mut previous = None::<u16>;
    loop {
        let packet = match timeout(Duration::from_secs(30), track.read_rtp()).await {
            Ok(Ok((packet, _))) => packet,
            Ok(Err(_)) => return,
            Err(_) if sink.is_closed() => return,
            Err(_) => continue, // Opus DTX can remain quiet for an extended period.
        };
        if sink.is_closed() {
            return;
        }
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
                if sink
                    .try_send(Frame {
                        peer,
                        received: now,
                        samples,
                    })
                    .is_err()
                    && sink.is_closed()
                {
                    return;
                }
                filled = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn microphone_offer_matches_browser_opus_sdp() {
        let mut engine = MediaEngine::default();
        engine.register_default_codecs().unwrap();
        let api = APIBuilder::new().with_media_engine(engine).build();
        let connection = api
            .new_peer_connection(RTCConfiguration::default())
            .await
            .unwrap();
        let track = Arc::new(TrackLocalStaticSample::new(
            microphone_codec(),
            "audio".into(),
            "fixture".into(),
        ));
        connection.add_track(track).await.unwrap();
        let offer = connection.create_offer(None).await.unwrap();
        assert!(offer.sdp.contains("opus/48000/2"));
        assert!(offer.sdp.contains("a=sendrecv"));
        connection.close().await.unwrap();
    }

    #[test]
    fn mono_opus_frames_are_decodable_at_native_rate() {
        let mut encoder =
            opus::Encoder::new(AUDIO_RATE, opus::Channels::Mono, opus::Application::Voip).unwrap();
        let mut decoder = opus::Decoder::new(AUDIO_RATE, opus::Channels::Mono).unwrap();
        let pcm: [i16; AUDIO_SAMPLES] =
            std::array::from_fn(|i| ((i as f32 * 0.11).sin() * 5000.0) as i16);
        let mut encoded = [0; 1024];
        let mut decoded = [0; AUDIO_SAMPLES];
        let len = encoder.encode(&pcm, &mut encoded).unwrap();
        let samples = decoder
            .decode(&encoded[..len], &mut decoded, false)
            .unwrap();
        assert_eq!(samples, AUDIO_SAMPLES);
        assert!(decoded.iter().any(|sample| sample.unsigned_abs() > 100));
    }
}
