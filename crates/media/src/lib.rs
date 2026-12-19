use std::{
    collections::{HashMap, VecDeque},
    io::Cursor,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use belka_api::Api;
use belka_crypto::{Pins, Session, open_media, seal_media};
use belka_protocol::{AUDIO_RATE, AUDIO_SAMPLES, Command, MAX_FRAME_AGE_MS, Peer};
use cpal::{
    Device, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use futures_util::{SinkExt, StreamExt};
use tokio::{
    sync::{mpsc, oneshot, watch},
    time,
};
use tokio_tungstenite::tungstenite::Message;

pub mod video;
pub mod voice_note;

const MAX_AGE: Duration = Duration::from_millis(MAX_FRAME_AGE_MS);
const MAX_QUEUE: usize = 10;
const PRIME: usize = 5;
type Samples = [i16; AUDIO_SAMPLES];

#[derive(Clone, Debug)]
pub enum Notice {
    Started {
        microphone: bool,
        output: bool,
    },
    Video {
        from: i64,
        kind: u8,
        width: u32,
        height: u32,
        rgba: Arc<[u8]>,
    },
    Stopped,
    Failed(String),
}

#[derive(Default)]
pub struct Controls {
    pub muted: AtomicBool,
    pub deafened: AtomicBool,
}

struct Frame {
    received: Instant,
    samples: Samples,
}

#[derive(Default)]
struct Queue {
    pending: VecDeque<Frame>,
    playing: Option<Frame>,
    offset: usize,
    primed: bool,
    last_frame: Option<Instant>,
}

impl Queue {
    fn push(&mut self, frame: Frame) {
        self.last_frame = Some(frame.received);
        while self.pending.len() >= MAX_QUEUE {
            self.pending.pop_front();
        }
        self.pending.push_back(frame);
    }

    fn next(&mut self, now: Instant) -> i16 {
        if self
            .playing
            .as_ref()
            .is_some_and(|frame| now.duration_since(frame.received) >= MAX_AGE)
        {
            self.playing = None;
            self.primed = false;
        }
        if self.playing.is_none() {
            while self
                .pending
                .front()
                .is_some_and(|frame| now.duration_since(frame.received) >= MAX_AGE)
            {
                self.pending.pop_front();
            }
            if !self.primed && self.pending.len() < PRIME {
                return 0;
            }
            self.playing = self.pending.pop_front();
            self.offset = 0;
            self.primed = self.playing.is_some();
        }
        let Some(frame) = &self.playing else {
            return 0;
        };
        let sample = frame.samples[self.offset];
        self.offset += 1;
        if self.offset == AUDIO_SAMPLES {
            self.playing = None;
        }
        sample
    }
}

const RTC_AUDIO: u8 = 4;

#[derive(Clone, Default)]
pub struct Playback {
    sources: Arc<Mutex<HashMap<(i64, u8), Queue>>>,
}

impl Playback {
    pub fn rtc(&self, user: i64, received: Instant, samples: Samples) {
        self.push(user, RTC_AUDIO, Frame { received, samples });
    }

    fn push(&self, user: i64, kind: u8, frame: Frame) {
        if let Ok(mut sources) = self.sources.lock() {
            sources.entry((user, kind)).or_default().push(frame);
        }
    }

    pub fn rtc_active(&self) -> bool {
        let now = Instant::now();
        self.sources.try_lock().is_ok_and(|sources| {
            sources.iter().any(|(&(_, kind), queue)| {
                kind == RTC_AUDIO
                    && queue
                        .last_frame
                        .is_some_and(|last| now.duration_since(last) < MAX_AGE)
            })
        })
    }

    pub fn clear_rtc(&self) {
        if let Ok(mut sources) = self.sources.lock() {
            sources.retain(|&(_, kind), _| kind != RTC_AUDIO);
        }
    }
}

fn input<T: Sample + SizedSample>(
    device: &Device,
    config: &StreamConfig,
    tx: mpsc::Sender<Frame>,
) -> Result<Stream, cpal::BuildStreamError>
where
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels);
    let rate = u64::from(config.sample_rate.0);
    let mut phase = 0;
    let mut index = 0;
    let mut buffer = [0; AUDIO_SAMPLES];
    device.build_input_stream(
        config,
        move |data: &[T], _| {
            for channels in data.chunks_exact(channels) {
                let mono = channels
                    .iter()
                    .map(|sample| sample.to_sample::<f32>())
                    .sum::<f32>()
                    / channels.len() as f32;
                phase += u64::from(AUDIO_RATE);
                while phase >= rate {
                    phase -= rate;
                    buffer[index] = (mono.clamp(-1.0, 1.0) * 32767.0) as i16;
                    index += 1;
                    if index == AUDIO_SAMPLES {
                        index = 0;
                        let _ = tx.try_send(Frame {
                            received: Instant::now(),
                            samples: buffer,
                        });
                    }
                }
            }
        },
        |_| {},
        None,
    )
}

fn output<T: Sample + SizedSample + FromSample<f32>>(
    device: &Device,
    config: &StreamConfig,
    playback: Playback,
    controls: Arc<Controls>,
) -> Result<Stream, cpal::BuildStreamError> {
    let channels = usize::from(config.channels);
    let rate = u64::from(config.sample_rate.0);
    let mut phase = 0;
    let mut value = 0;
    device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            let now = Instant::now();
            let muted = controls.deafened.load(Ordering::Relaxed);
            let mut sources = playback.sources.try_lock().ok();
            let mut rtc_peers = [0; 64];
            let mut rtc_count = 0;
            if let Some(sources) = &sources {
                for (&(peer, kind), queue) in sources.iter() {
                    if kind == RTC_AUDIO
                        && queue
                            .last_frame
                            .is_some_and(|last| now.duration_since(last) < MAX_AGE)
                        && rtc_count < rtc_peers.len()
                    {
                        rtc_peers[rtc_count] = peer;
                        rtc_count += 1;
                    }
                }
            }
            for channels in data.chunks_exact_mut(channels) {
                phase += u64::from(AUDIO_RATE);
                while phase >= rate {
                    phase -= rate;
                    value = sources.as_mut().map_or(0, |sources| {
                        sources
                            .iter_mut()
                            .map(|(&(peer, kind), queue)| {
                                let sample = queue.next(now);
                                if kind == 0 && rtc_peers[..rtc_count].contains(&peer) {
                                    0
                                } else {
                                    i32::from(sample)
                                }
                            })
                            .sum::<i32>()
                    });
                }
                let normalized = if muted {
                    0.0
                } else {
                    value.clamp(-32768, 32767) as f32 / 32768.0
                };
                channels.fill(T::from_sample(normalized));
            }
        },
        |_| {},
        None,
    )
}

fn microphone(host: &cpal::Host, tx: mpsc::Sender<Frame>) -> Option<Stream> {
    host.default_input_device().and_then(|device| {
        let supported = device.default_input_config().ok()?;
        let config = supported.config();
        let stream = match supported.sample_format() {
            SampleFormat::F32 => input::<f32>(&device, &config, tx),
            SampleFormat::I16 => input::<i16>(&device, &config, tx),
            SampleFormat::U16 => input::<u16>(&device, &config, tx),
            _ => return None,
        }
        .ok()?;
        stream.play().ok()?;
        Some(stream)
    })
}

fn audio(
    tx: mpsc::Sender<Frame>,
    mixer: Playback,
    controls: Arc<Controls>,
    stop: oneshot::Receiver<()>,
    notices: mpsc::Sender<Notice>,
) {
    let host = cpal::default_host();
    let capture = microphone(&host, tx);
    let playback = host.default_output_device().and_then(|device| {
        let supported = device.default_output_config().ok()?;
        let config = supported.config();
        let stream = match supported.sample_format() {
            SampleFormat::F32 => output::<f32>(&device, &config, mixer, controls),
            SampleFormat::I16 => output::<i16>(&device, &config, mixer, controls),
            SampleFormat::U16 => output::<u16>(&device, &config, mixer, controls),
            _ => return None,
        }
        .ok()?;
        stream.play().ok()?;
        Some(stream)
    });
    let _ = notices.blocking_send(Notice::Started {
        microphone: capture.is_some(),
        output: playback.is_some(),
    });
    let _ = stop.blocking_recv();
}

pub struct Relay {
    pub api: Api,
    pub session: Arc<Session>,
    pub pins: Arc<dyn Pins>,
    pub room: i64,
    pub ticket: String,
    pub controls: Arc<Controls>,
    pub control: mpsc::Sender<Command>,
    pub playback: Playback,
    pub video: mpsc::Receiver<video::Capture>,
    pub recipients: watch::Receiver<Vec<i64>>,
}

impl Relay {
    pub async fn run(mut self, notices: mpsc::Sender<Notice>, mut stop: oneshot::Receiver<()>) {
        let result = tokio::select! {
            _ = &mut stop => return,
            result = self.connected(&notices) => result,
        };
        let _ = self.control.try_send(Command::VoiceActivity {
            conversation_id: self.room,
            speaking: false,
        });
        let notice = match result {
            Ok(()) => Notice::Stopped,
            Err(error) => Notice::Failed(error.to_string()),
        };
        let _ = notices.send(notice).await;
    }

    async fn connected(&mut self, notices: &mpsc::Sender<Notice>) -> Result<(), belka_api::Error> {
        let fetch_keys = || fetch_peers(&self.api, &self.session, self.pins.as_ref(), self.room);
        let (socket, mut keys) =
            tokio::try_join!(self.api.media_socket(self.room, &self.ticket), fetch_keys())?;
        let (mut wire_tx, mut wire_rx) = socket.split();
        let (capture_tx, mut capture_rx) = mpsc::channel::<Frame>(MAX_QUEUE);
        let (_audio_lifetime, audio_stop) = oneshot::channel();
        let audio_mixer = self.playback.clone();
        let audio_controls = self.controls.clone();
        let audio_notices = notices.clone();
        tokio::task::spawn_blocking(move || {
            audio(
                capture_tx,
                audio_mixer,
                audio_controls,
                audio_stop,
                audio_notices,
            )
        });
        let mut refresh = time::interval_at(
            time::Instant::now() + Duration::from_secs(2),
            Duration::from_secs(2),
        );
        refresh.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
        let mut speaking = false;
        let mut last_loud = None;
        let mut last_sound = None;
        let mut last_sent = None;
        let mut next_keys = Box::pin(fetch_keys());
        let mut refreshing = true;
        let (image_tx, mut image_rx) = mpsc::channel::<(i64, u8, Instant, Vec<u8>)>(4);
        let video_notices = notices.clone();
        tokio::task::spawn_blocking(move || {
            while let Some((from, kind, received, jpeg)) = image_rx.blocking_recv() {
                if received.elapsed() >= MAX_AGE {
                    continue;
                }
                if let Some((width, height, rgba)) = video::decode(&jpeg) {
                    if received.elapsed() < MAX_AGE {
                        let _ = video_notices.try_send(Notice::Video {
                            from,
                            kind,
                            width,
                            height,
                            rgba: rgba.into(),
                        });
                    }
                }
            }
        });
        loop {
            tokio::select! {
                _ = notices.closed() => return Ok(()),
                _ = refresh.tick(), if !refreshing => {
                    next_keys.set(fetch_keys());
                    refreshing = true;
                }
                result = &mut next_keys, if refreshing => {
                    refreshing = false;
                    match result {
                        Ok(updated) => {
                            keys = updated;
                            if let Ok(mut sources) = self.playback.sources.lock() {
                                sources.retain(|(user, kind), _| *kind == RTC_AUDIO || keys.contains_key(user));
                            }
                        }
                        Err(belka_api::Error::Crypto(error)) => return Err(error.into()),
                        Err(_) => {}
                    }
                }
                Some(frame) = capture_rx.recv() => {
                    let now = Instant::now();
                    if now.duration_since(frame.received) >= MAX_AGE { continue; }
                    let muted = self.controls.muted.load(Ordering::Relaxed);
                    let peak = if muted { 0 } else { frame.samples.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0) };
                    if peak > 1800 { last_loud = Some(now); }
                    if peak > 300 { last_sound = Some(now); }
                    let speaking_now = !muted && last_loud.is_some_and(|t| now.duration_since(t) < Duration::from_millis(350));
                    if speaking != speaking_now {
                        speaking = speaking_now;
                        let _ = self.control.try_send(Command::VoiceActivity { conversation_id: self.room, speaking });
                    }
                    if muted || !last_sound.is_some_and(|t| now.duration_since(t) < Duration::from_millis(240))
                        || last_sent.is_some_and(|t| now.duration_since(t) < Duration::from_millis(17)) { continue; }
                    last_sent = Some(now);
                    let bytes: Vec<_> = frame.samples.into_iter().flat_map(i16::to_le_bytes).collect();
                    let recipients = self.recipients.borrow().clone();
                    for peer in recipients {
                        let Some(key) = keys.get(&peer) else { continue; };
                        let packet = seal_media(key, self.room, self.session.id, peer, 0, &bytes)?;
                        if !matches!(time::timeout(Duration::from_millis(150), wire_tx.send(Message::binary(packet))).await, Ok(Ok(()))) {
                            return Err(belka_api::Error::Socket);
                        }
                    }
                }
                Some(frame) = self.video.recv(), if capture_rx.is_empty() => {
                    if frame.at.elapsed() >= MAX_AGE || !frame.active() { continue; }
                    let recipients = self.recipients.borrow().clone();
                    for peer in recipients {
                        let Some(key) = keys.get(&peer) else { continue; };
                        if frame.at.elapsed() >= MAX_AGE || !frame.active() || !capture_rx.is_empty() { break; }
                        let packet = seal_media(key, self.room, self.session.id, peer, frame.source.wire_kind(), &frame.jpeg)?;
                        if !matches!(time::timeout(Duration::from_millis(50), wire_tx.send(Message::binary(packet))).await, Ok(Ok(()))) {
                            return Err(belka_api::Error::Socket);
                        }
                    }
                    if frame.active() {
                        let _ = image_tx.try_send((self.session.id, frame.source.wire_kind(), frame.at, frame.jpeg));
                    }
                }
                msg = wire_rx.next() => match msg {
                    Some(Ok(Message::Binary(packet))) => {
                        let received = Instant::now();
                        let Some(id) = packet.get(..8).and_then(|b| <[u8; 8]>::try_from(b).ok()).map(i64::from_be_bytes) else { continue; };
                        let Some(key) = keys.get(&id) else { continue; };
                        let Ok((from, kind, data)) = open_media(key, self.room, self.session.id, &packet) else { continue; };
                        match kind {
                            0 | 3 if data.len() == AUDIO_SAMPLES * 2 => {
                                let mut samples = [0; AUDIO_SAMPLES];
                                for (sample, bytes) in samples.iter_mut().zip(data.chunks_exact(2)) {
                                    *sample = i16::from_le_bytes([bytes[0], bytes[1]]);
                                }
                                self.playback.push(from, kind, Frame { received, samples });
                            }
                            1 | 2 => { let _ = image_tx.try_send((from, kind, received, data)); }
                            _ => {}
                        }
                    }
                    Some(Ok(Message::Ping(_))) => {
                        if !matches!(time::timeout(Duration::from_millis(150), wire_tx.flush()).await, Ok(Ok(()))) {
                            return Err(belka_api::Error::Socket);
                        }
                    }
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return Err(belka_api::Error::Socket),
                    _ => {}
                }
            }
        }
    }
}

async fn fetch_peers(
    api: &Api,
    session: &Session,
    pins: &dyn Pins,
    room: i64,
) -> Result<HashMap<i64, zeroize::Zeroizing<[u8; 32]>>, belka_api::Error> {
    let peers: Vec<Peer> = api.get(&format!("/conversations/{room}/keys")).await?;
    peers
        .iter()
        .filter(|p| p.user_id != session.id)
        .map(|p| Ok((p.user_id, session.pair_key(pins, p)?)))
        .collect()
}

pub fn play(bytes: Vec<u8>, repeat: bool, stop: Option<oneshot::Receiver<()>>) {
    std::thread::spawn(move || {
        let Ok((_output, handle)) = rodio::OutputStream::try_default() else {
            return;
        };
        let Ok(sink) = rodio::Sink::try_new(&handle) else {
            return;
        };
        if repeat {
            use rodio::Source;
            let Ok(source) = rodio::Decoder::new(Cursor::new(bytes)) else {
                return;
            };
            sink.append(source.repeat_infinite());
        } else if let Ok(source) = rodio::Decoder::new(Cursor::new(bytes.clone())) {
            sink.append(source);
        } else if let Some(pcm) =
            decode_ogg_opus(&bytes).or_else(|| voice_note::decode_webm_opus(&bytes))
        {
            sink.append(rodio::buffer::SamplesBuffer::new(1, AUDIO_RATE, pcm));
        }
        if let Some(stop) = stop {
            let _ = stop.blocking_recv();
        } else {
            sink.sleep_until_end();
        }
    });
}

pub async fn play_until_end(bytes: Vec<u8>, mut stop: oneshot::Receiver<()>) -> bool {
    tokio::task::spawn_blocking(move || {
        let Ok((_output, handle)) = rodio::OutputStream::try_default() else {
            return false;
        };
        let Ok(sink) = rodio::Sink::try_new(&handle) else {
            return false;
        };
        if let Ok(source) = rodio::Decoder::new(Cursor::new(bytes.clone())) {
            sink.append(source);
        } else if let Some(pcm) =
            decode_ogg_opus(&bytes).or_else(|| voice_note::decode_webm_opus(&bytes))
        {
            sink.append(rodio::buffer::SamplesBuffer::new(1, AUDIO_RATE, pcm));
        } else {
            return false;
        }
        while !sink.empty() && matches!(stop.try_recv(), Err(oneshot::error::TryRecvError::Empty)) {
            std::thread::park_timeout(Duration::from_millis(40));
        }
        sink.empty()
    })
    .await
    .unwrap_or(false)
}

fn decode_ogg_opus(bytes: &[u8]) -> Option<Vec<i16>> {
    let mut reader = ogg::PacketReader::new(Cursor::new(bytes));
    let header = reader.read_packet().ok()??;
    if !header.data.starts_with(b"OpusHead") {
        return None;
    }
    let tags = reader.read_packet().ok()??;
    if !tags.data.starts_with(b"OpusTags") {
        return None;
    }
    let mut decoder = opus::Decoder::new(AUDIO_RATE, opus::Channels::Mono).ok()?;
    let mut buffer = [0; 2880];
    let mut pcm = Vec::new();
    while let Some(packet) = reader.read_packet().ok()? {
        if pcm.len() >= AUDIO_RATE as usize * 120 {
            return None;
        }
        let samples = decoder.decode(&packet.data, &mut buffer, false).ok()?;
        pcm.extend_from_slice(&buffer[..samples]);
    }
    Some(pcm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_discards_stale_frames_and_reprimes_after_an_outage() {
        let mut queue = Queue::default();
        let start = Instant::now();
        for _ in 0..PRIME {
            queue.push(Frame {
                received: start,
                samples: [1200; AUDIO_SAMPLES],
            });
        }
        assert_eq!(queue.next(start), 1200);
        let reconnected = start + Duration::from_secs(6);
        assert_eq!(queue.next(reconnected), 0);
        for step in 0..PRIME {
            let now = reconnected + Duration::from_millis(20 * step as u64);
            queue.push(Frame {
                received: now,
                samples: [-2300; AUDIO_SAMPLES],
            });
            let expected = if step + 1 == PRIME { -2300 } else { 0 };
            assert_eq!(queue.next(now), expected);
        }
    }

    #[test]
    fn playback_queue_drops_the_oldest_frame_on_overflow() {
        let mut queue = Queue::default();
        let now = Instant::now();
        for i in 0..MAX_QUEUE + 3 {
            queue.push(Frame {
                received: now,
                samples: [i as i16; AUDIO_SAMPLES],
            });
        }
        assert_eq!(queue.pending.len(), MAX_QUEUE);
        assert_eq!(queue.next(now), 3);
    }
}
