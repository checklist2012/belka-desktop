use std::{
    collections::{HashMap, HashSet, VecDeque},
    io::Cursor,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use belka_api::Api;
mod voice_codec;
use belka_crypto::{Pins, Session, open_media, seal_media};
use belka_protocol::{AUDIO_RATE, AUDIO_SAMPLES, Command, MAX_FRAME_AGE_MS, Peer};
use cpal::{
    Device, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use futures_util::{SinkExt, StreamExt};
use tokio::{
    sync::{broadcast, mpsc, oneshot, watch},
    time,
};
use tokio_tungstenite::tungstenite::Message;
use zeroize::Zeroizing;

pub mod video;
pub mod voice_note;

const MAX_AGE: Duration = Duration::from_millis(MAX_FRAME_AGE_MS);
// Audio gets a much more tolerant adaptive jitter window than video.
const AUDIO_MAX_AGE: Duration = Duration::from_millis(650);
const MAX_QUEUE: usize = 18;
const PRIME: usize = 3;
pub type Samples = [i16; AUDIO_SAMPLES];

#[derive(Debug, thiserror::Error)]
enum AudioError {
    #[error("Unsupported audio configuration")]
    Unsupported,
    #[error("Could not build the audio stream")]
    Build(#[from] cpal::BuildStreamError),
}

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
        rgba: Vec<u8>,
    },
    Stopped,
    Failed(String),
}

#[derive(Default)]
pub struct Controls {
    pub muted: AtomicBool,
    pub deafened: AtomicBool,
    pub admin_muted: AtomicBool,
    pub screen_audio: AtomicBool,
    pub push_to_talk: AtomicBool,
    pub ptt_held: AtomicBool,
    pub noise: Arc<AtomicBool>,
    screen_audio_device: Mutex<String>,
    microphone_device: Mutex<String>,
    output_device: Mutex<String>,
}

impl Controls {
    pub fn set_screen_audio_device(&self, device: String) {
        if let Ok(mut current) = self.screen_audio_device.lock() {
            *current = device;
        }
    }

    pub fn screen_audio_device(&self) -> String {
        self.screen_audio_device
            .lock()
            .map(|device| device.clone())
            .unwrap_or_default()
    }

    pub fn set_microphone_device(&self, device: String) {
        if let Ok(mut current) = self.microphone_device.lock() {
            *current = device;
        }
    }

    pub fn microphone_device(&self) -> String {
        self.microphone_device
            .lock()
            .map(|device| device.clone())
            .unwrap_or_default()
    }

    pub fn set_output_device(&self, device: String) {
        if let Ok(mut current) = self.output_device.lock() {
            *current = device;
        }
    }

    pub fn output_device(&self) -> String {
        self.output_device
            .lock()
            .map(|device| device.clone())
            .unwrap_or_default()
    }

    /// Effective microphone gate shared by the WebSocket relay and WebRTC.
    pub fn microphone_blocked(&self) -> bool {
        self.muted.load(Ordering::Relaxed)
            || self.deafened.load(Ordering::Relaxed)
            || self.admin_muted.load(Ordering::Relaxed)
            || (self.push_to_talk.load(Ordering::Relaxed) && !self.ptt_held.load(Ordering::Relaxed))
    }
}

struct Frame {
    received: Instant,
    samples: Samples,
}

struct Queue {
    pending: VecDeque<Frame>,
    playing: Option<Frame>,
    offset: usize,
    primed: bool,
    last_frame: Option<Instant>,
    last_arrival: Option<Instant>,
    /// Adaptive prebuffer target (in 20 ms frames): 60 ms on a clean network,
    /// rising up to ~320 ms when inter-arrival jitter is observed.
    target: usize,
    stable_frames: u8,
    gain: f32,
    last_sample: f32,
}

impl Default for Queue {
    fn default() -> Self {
        Self {
            pending: VecDeque::new(),
            playing: None,
            offset: 0,
            primed: false,
            last_frame: None,
            last_arrival: None,
            target: PRIME,
            stable_frames: 0,
            gain: 0.0,
            last_sample: 0.0,
        }
    }
}

impl Queue {
    fn push(&mut self, frame: Frame) {
        let now = frame.received;
        if let Some(last) = self.last_arrival {
            let gap_ms = now.duration_since(last).as_millis() as usize;
            if gap_ms > 500 {
                // Long outage / fresh stream: restart with the clean-network
                // prebuffer target instead of treating the gap as jitter.
                self.target = PRIME;
                self.pending.clear();
                self.playing = None;
                self.primed = false;
                self.stable_frames = 0;
            } else if gap_ms > 45 {
                let needed = (gap_ms / 20 + 2).clamp(PRIME, MAX_QUEUE - 2);
                self.target = self.target.max(needed);
                self.stable_frames = 0;
            } else if gap_ms <= 28 {
                self.stable_frames = self.stable_frames.saturating_add(1);
                if self.stable_frames >= 50 { self.target = self.target.saturating_sub(1).max(PRIME); self.stable_frames = 0; }
            } else { self.stable_frames = 0; }
        }
        self.last_arrival = Some(now);
        self.last_frame = Some(now);
        while self.pending.len() >= MAX_QUEUE {
            self.pending.pop_front();
        }
        self.pending.push_back(frame);
    }

    fn next(&mut self, now: Instant) -> i16 {
        if self
            .playing
            .as_ref()
            .is_some_and(|frame| now.duration_since(frame.received) >= AUDIO_MAX_AGE)
        {
            self.playing = None;
            self.primed = false;
            self.gain = 0.0;
            self.last_sample = 0.0;
        }
        if self.playing.is_none() {
            while self
                .pending
                .front()
                .is_some_and(|frame| now.duration_since(frame.received) >= AUDIO_MAX_AGE)
            {
                self.pending.pop_front();
            }
            if !self.primed && self.pending.len() < self.target && !self.pending.front().is_some_and(|frame| now.duration_since(frame.received) >= Duration::from_millis((self.target * 20) as u64)) {
                return self.fade_out();
            }
            self.playing = self.pending.pop_front();
            self.offset = 0;
            self.primed = self.playing.is_some();
        }
        let Some(frame) = &self.playing else {
            self.primed = false;
            return self.fade_out();
        };
        let sample = frame.samples[self.offset];
        self.offset += 1;
        if self.offset == AUDIO_SAMPLES {
            self.playing = None;
        }
        self.last_sample = sample as f32;
        self.gain = (self.gain + 1.0 / 192.0).min(1.0);
        (self.last_sample * self.gain) as i16
    }

    fn fade_out(&mut self) -> i16 {
        self.gain = (self.gain - 1.0 / 192.0).max(0.0);
        (self.last_sample * self.gain) as i16
    }
}

const RTC_AUDIO: u8 = 4;

#[derive(Clone, Default)]
pub struct Playback {
    sources: Arc<Mutex<HashMap<(i64, u8), Queue>>>,
    muted: Arc<Mutex<HashSet<i64>>>,
    volumes: Arc<Mutex<HashMap<i64, f32>>>,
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

    fn retain_sources(&self, keys: &HashMap<i64, Zeroizing<[u8; 32]>>) {
        if let Ok(mut sources) = self.sources.lock() {
            sources.retain(|(user, kind), _| *kind == RTC_AUDIO || keys.contains_key(user));
        }
    }

    pub fn set_muted(&self, user: i64, muted: bool) {
        if let Ok(mut users) = self.muted.lock() {
            if muted {
                users.insert(user);
            } else {
                users.remove(&user);
            }
        }
    }

    pub fn is_muted(&self, user: i64) -> bool {
        self.muted
            .lock()
            .ok()
            .is_some_and(|users| users.contains(&user))
    }

    pub fn toggle_muted(&self, user: i64) -> bool {
        let muted = !self.is_muted(user);
        self.set_muted(user, muted);
        muted
    }

    pub fn set_volume(&self, user: i64, volume: f32) {
        if let Ok(mut volumes) = self.volumes.lock() {
            volumes.insert(user, volume.clamp(0.0, 2.0));
        }
    }

    pub fn volume(&self, user: i64) -> f32 {
        self.volumes
            .lock()
            .ok()
            .and_then(|volumes| volumes.get(&user).copied())
            .unwrap_or(1.0)
    }

    pub fn change_volume(&self, user: i64, delta: f32) -> f32 {
        let next = (self.volume(user) + delta).clamp(0.0, 2.0);
        self.set_volume(user, next);
        next
    }
}

/// Fractional linear resampler for microphone input to 24 kHz. Output timing
/// advances in fractional input-sample units, so speed is preserved at both
/// 44.1 kHz and 48 kHz (and at lower rates with several outputs per input).
struct ResampleIn {
    step: f64,
    position: f64,
    previous: f32,
    has_previous: bool,
}

impl ResampleIn {
    fn new(rate: u32) -> Self {
        let rate = f64::from(rate.max(1));
        Self {
            step: rate / f64::from(AUDIO_RATE),
            position: 0.0,
            previous: 0.0,
            has_previous: false,
        }
    }

    fn push(&mut self, sample: f32, mut emit: impl FnMut(f32)) {
        if !self.has_previous {
            self.previous = sample;
            self.has_previous = true;
            self.position = 0.0;
            return;
        }
        while self.position < 1.0 {
            let alpha = self.position.clamp(0.0, 1.0) as f32;
            emit(self.previous + (sample - self.previous) * alpha);
            self.position += self.step;
        }
        self.position -= 1.0;
        self.previous = sample;
    }
}

/// Fractional linear resampler from 24 kHz source samples to the output
/// device rate. Adjacent source samples are interpolated; silence remains 0.
struct ResampleOut {
    step: f64,
    position: f64,
    previous: i16,
    next: Option<i16>,
    initialized: bool,
}

impl ResampleOut {
    fn new(rate: u32) -> Self {
        let rate = f64::from(rate.max(1));
        Self {
            step: f64::from(AUDIO_RATE) / rate,
            position: 0.0,
            previous: 0,
            next: None,
            initialized: false,
        }
    }

    fn pull(&mut self, mut source: impl FnMut() -> i16) -> f32 {
        if !self.initialized {
            self.previous = source();
            self.initialized = true;
            self.position = 0.0;
        }
        let next = match self.next {
            Some(value) => value,
            None => {
                let value = source();
                self.next = Some(value);
                value
            }
        };
        let alpha = self.position.clamp(0.0, 1.0) as f32;
        let out = f32::from(self.previous) + (f32::from(next) - f32::from(self.previous)) * alpha;
        self.position += self.step;
        while self.position >= 1.0 {
            self.position -= 1.0;
            self.previous = next;
            self.next = Some(source());
        }
        out
    }
}

/// Continuous speech normalization for microphone frames only. The quiet
/// noise floor cannot command makeup gain; peak limiting avoids PCM overload.
struct VoiceLevel {
    noise_gain: f32,
    voice_gain: f32,
    applied_gain: f32,
    noise_floor: f32,
    last_rms: f32,
    stationary_frames: usize,
}

impl Default for VoiceLevel {
    fn default() -> Self {
        Self { noise_gain: 1.0, voice_gain: 1.0, applied_gain: 1.0, noise_floor: 16.0, last_rms: 0.0, stationary_frames: 0 }
    }
}

impl VoiceLevel {
    fn process(&mut self, samples: &mut Samples, suppress: bool) {
        let rms = (samples.iter().map(|&v| (v as f32).powi(2)).sum::<f32>() / AUDIO_SAMPLES as f32).sqrt();
        self.stationary_frames = if rms < 200.0 && (rms - self.last_rms).abs() < (rms * 0.1).max(12.0) {
            (self.stationary_frames + 1).min(50)
        } else { 0 };
        self.last_rms = rms;
        if rms < self.noise_floor * 1.8 || rms < 8.0 || self.stationary_frames >= 15 {
            self.noise_floor += (rms.clamp(4.0, 140.0) - self.noise_floor) * 0.04;
        }
        let onset = (self.noise_floor * 1.6).max(12.0);
        let t = ((rms - onset) / (self.noise_floor * 2.0).max(15.0)).clamp(0.0, 1.0);
        let speech = t * t * (3.0 - 2.0 * t);
        let wanted_noise = if suppress { 0.18 + 0.82 * speech } else { 1.0 };
        let next_noise = self.noise_gain + (wanted_noise - self.noise_gain) * if wanted_noise > self.noise_gain { 0.4 } else { 0.04 };
        let wanted = if speech > 0.0 { (2600.0 / rms.max(1.0)).clamp(0.35, 16.0) } else { 1.0 };
        self.voice_gain += (wanted - self.voice_gain) * if wanted > self.voice_gain { 0.2 } else { 0.35 };
        let next_gain = 1.0 + (self.voice_gain - 1.0) * speech;
        for (i, sample) in samples.iter_mut().enumerate() {
            let alpha = (i + 1) as f32 / AUDIO_SAMPLES as f32;
            let noise = self.noise_gain + (next_noise - self.noise_gain) * alpha;
            let boost = self.applied_gain + (next_gain - self.applied_gain) * alpha;
            let mut value = *sample as f32 * noise * boost;
            let magnitude = value.abs();
            if magnitude > 24000.0 {
                let excess = magnitude - 24000.0;
                value = value.signum() * (24000.0 + 6000.0 * excess / (6000.0 + excess));
            }
            *sample = value.round() as i16;
        }
        self.noise_gain = next_noise;
        self.applied_gain = next_gain;
    }
}

fn input<T: Sample + SizedSample>(
    device: &Device,
    config: &StreamConfig,
    noise_suppression: Option<Arc<AtomicBool>>,
    rtc_audio: Option<broadcast::Sender<Samples>>,
    mut emit: impl FnMut(Frame) + Send + 'static,
) -> Result<Stream, AudioError>
where
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels);
    let rate = u32::from(config.sample_rate.0);
    if channels == 0 || rate == 0 {
        return Err(AudioError::Unsupported);
    }
    let mut resampler = ResampleIn::new(rate);
    let mut buffer = [0i16; AUDIO_SAMPLES];
    let mut index = 0usize;
    let mut voice_level = VoiceLevel::default();
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                for frame in data.chunks_exact(channels) {
                    let mono = frame
                        .iter()
                        .map(|sample| sample.to_sample::<f32>())
                        .sum::<f32>()
                        / channels as f32;
                    resampler.push(mono, |sample| {
                        buffer[index] = (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
                        index += 1;
                        if index == AUDIO_SAMPLES {
                            index = 0;
                            let mut samples = buffer;
                            // Some(noise) identifies the microphone. Screen audio
                            // and voice notes retain their original amplitude.
                            if let Some(enabled) = &noise_suppression {
                                voice_level.process(&mut samples, enabled.load(Ordering::Relaxed));
                            }
                            if let Some(rtc) = &rtc_audio {
                                let _ = rtc.send(samples);
                            }
                            emit(Frame {
                                received: Instant::now(),
                                samples,
                            });
                        }
                    });
                }
            },
            |_| {},
            None,
        )
        .map_err(AudioError::Build)
}

fn output<T: Sample + SizedSample + FromSample<f32>>(
    device: &Device,
    config: &StreamConfig,
    playback: Playback,
    controls: Arc<Controls>,
) -> Result<Stream, AudioError> {
    let channels = usize::from(config.channels);
    let rate = u32::from(config.sample_rate.0);
    if channels == 0 || rate == 0 {
        return Err(AudioError::Unsupported);
    }
    let sources = playback.sources.clone();
    let muted_users = playback.muted.clone();
    let volumes = playback.volumes.clone();
    let mut resampler = ResampleOut::new(rate);
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                let now = Instant::now();
                let deafened = controls.deafened.load(Ordering::Relaxed);
                if deafened {
                    let silence = T::from_sample(0.0f32);
                    data.fill(silence);
                    return;
                }
                let mut sources = sources.try_lock().ok();
                let muted = muted_users.try_lock().ok();
                let volumes = volumes.try_lock().ok();
                let mut rtc_peers = [0i64; 64];
                let mut rtc_count = 0usize;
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
                for frame in data.chunks_exact_mut(channels) {
                    let mixed = resampler.pull(|| {
                        let Some(sources) = sources.as_deref_mut() else {
                            return 0;
                        };
                        let mut sum = 0i32;
                        for (&(peer, kind), queue) in sources.iter_mut() {
                            let mut sample = queue.next(now);
                            if kind == 0 && rtc_peers[..rtc_count].contains(&peer) {
                                sample = 0;
                            }
                            if muted.as_deref().is_some_and(|muted| muted.contains(&peer)) {
                                sample = 0;
                            } else {
                                let volume = volumes
                                    .as_deref()
                                    .and_then(|volumes| volumes.get(&peer).copied())
                                    .unwrap_or(1.0)
                                    .clamp(0.0, 2.0);
                                sample = (f32::from(sample) * volume) as i16;
                            }
                            sum += i32::from(sample);
                        }
                        sum.clamp(-32768, 32767) as i16
                    });
                    let normalized = mixed.clamp(-32768.0, 32767.0) / 32768.0;
                    let converted = T::from_sample(normalized);
                    for channel in &mut *frame {
                        *channel = converted;
                    }
                }
            },
            |_| {},
            None,
        )
        .map_err(AudioError::Build)
}

fn microphone(host: &cpal::Host, tx: mpsc::Sender<Frame>) -> Option<Stream> {
    host.default_input_device().and_then(|device| {
        let supported = device.default_input_config().ok()?;
        let config = supported.config();
        let stream = match supported.sample_format() {
            SampleFormat::F32 => input::<f32>(&device, &config, None, None, move |frame| {
                let _ = tx.try_send(frame);
            }),
            SampleFormat::I16 => input::<i16>(&device, &config, None, None, move |frame| {
                let _ = tx.try_send(frame);
            }),
            SampleFormat::U16 => input::<u16>(&device, &config, None, None, move |frame| {
                let _ = tx.try_send(frame);
            }),
            _ => return None,
        }
        .ok()?;
        stream.play().ok()?;
        Some(stream)
    })
}

fn input_device(host: &cpal::Host, preferred: &str) -> Option<Device> {
    let chosen = if !preferred.trim().is_empty() {
        host.input_devices().ok().and_then(|devices| {
            devices
                .into_iter()
                .find(|device| device.name().is_ok_and(|name| name == preferred))
        })
    } else {
        None
    };
    chosen.or_else(|| host.default_input_device())
}

fn tagged_microphone(
    host: &cpal::Host,
    tx: mpsc::Sender<(u8, Frame)>,
    preferred: &str,
    noise: Arc<AtomicBool>,
    rtc_audio: Option<broadcast::Sender<Samples>>,
) -> Option<Stream> {
    let open = |device: Device| {
        let supported = device.default_input_config().ok()?;
        let config = supported.config();
        let tx = tx.clone();
        let noise = Some(noise.clone());
        let stream = match supported.sample_format() {
            SampleFormat::F32 => {
                input::<f32>(&device, &config, noise, rtc_audio.clone(), move |frame| {
                    let _ = tx.try_send((0, frame));
                })
            }
            SampleFormat::I16 => {
                input::<i16>(&device, &config, noise, rtc_audio.clone(), move |frame| {
                    let _ = tx.try_send((0, frame));
                })
            }
            SampleFormat::U16 => {
                input::<u16>(&device, &config, noise, rtc_audio.clone(), move |frame| {
                    let _ = tx.try_send((0, frame));
                })
            }
            _ => return None,
        }
        .ok()?;
        stream.play().ok()?;
        Some(stream)
    };
    input_device(host, preferred)
        .and_then(&open)
        .or_else(|| {
            if preferred.is_empty() {
                None
            } else {
                host.default_input_device().and_then(open)
            }
        })
}

fn monitor_device(host: &cpal::Host, preferred: &str) -> Option<Device> {
    let devices = host.input_devices().ok()?;
    let mut fallback = None;
    for device in devices {
        let Ok(name) = device.name() else {
            continue;
        };
        if !preferred.trim().is_empty() && name == preferred {
            return Some(device);
        }
        let lowered = name.to_ascii_lowercase();
        if lowered.contains("monitor")
            || lowered.contains("loopback")
            || lowered.contains("stereo mix")
            || lowered.contains("what u hear")
        {
            fallback = Some(device);
        }
    }
    fallback
}

fn monitor_capture(
    host: &cpal::Host,
    tx: mpsc::Sender<(u8, Frame)>,
    preferred: &str,
) -> Option<Stream> {
    let device = monitor_device(host, preferred)?;
    let supported = device.default_input_config().ok()?;
    let config = supported.config();
    let tx = tx.clone();
    let stream = match supported.sample_format() {
        SampleFormat::F32 => input::<f32>(&device, &config, None, None, move |frame| {
            let _ = tx.try_send((3, frame));
        }),
        SampleFormat::I16 => input::<i16>(&device, &config, None, None, move |frame| {
            let _ = tx.try_send((3, frame));
        }),
        SampleFormat::U16 => input::<u16>(&device, &config, None, None, move |frame| {
            let _ = tx.try_send((3, frame));
        }),
        _ => return None,
    }
    .ok()?;
    stream.play().ok()?;
    Some(stream)
}

fn output_stream(
    host: &cpal::Host,
    mixer: Playback,
    controls: Arc<Controls>,
    preferred: &str,
) -> Option<Stream> {
    let default = host.default_output_device();
    let chosen = if !preferred.trim().is_empty() {
        host.output_devices().ok().and_then(|devices| {
            devices
                .into_iter()
                .find(|device| device.name().is_ok_and(|name| name == preferred))
        })
    } else {
        None
    };
    let open = |device: Device| {
        let supported = device.default_output_config().ok()?;
        let config = supported.config();
        let stream = match supported.sample_format() {
            SampleFormat::F32 => output::<f32>(&device, &config, mixer.clone(), controls.clone()),
            SampleFormat::I16 => output::<i16>(&device, &config, mixer.clone(), controls.clone()),
            SampleFormat::U16 => output::<u16>(&device, &config, mixer.clone(), controls.clone()),
            _ => return None,
        }
        .ok()?;
        stream.play().ok()?;
        Some(stream)
    };
    chosen.and_then(&open).or_else(|| default.and_then(open))
}

pub fn output_devices() -> Vec<String> {
    let host = cpal::default_host();
    let mut names: Vec<String> = host
        .output_devices()
        .map(|devices| devices.filter_map(|device| device.name().ok()).collect())
        .unwrap_or_default();
    names.sort();
    names.dedup();
    names
}

pub fn input_devices() -> Vec<String> {
    let host = cpal::default_host();
    let mut names: Vec<String> = host
        .input_devices()
        .map(|devices| devices.filter_map(|device| device.name().ok()).collect())
        .unwrap_or_default();
    names.sort();
    names.dedup();
    names
}

#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
fn audio(
    tx: mpsc::Sender<(u8, Frame)>,
    mixer: Playback,
    controls: Arc<Controls>,
    mut stop: oneshot::Receiver<()>,
    notices: mpsc::Sender<Notice>,
    preferred: String,
    microphone: String,
    noise_suppression: bool,
    rtc_audio: Option<broadcast::Sender<Samples>>,
    started: oneshot::Sender<bool>,
) {
    let host = cpal::default_host();
    let _ = noise_suppression;
    let noise = controls.noise.clone();
    let mut microphone = microphone;
    let mut preferred = preferred;
    let mut capture = tagged_microphone(
        &host,
        tx.clone(),
        &microphone,
        noise.clone(),
        rtc_audio.clone(),
    );
    let mut playback = output_stream(&host, mixer.clone(), controls.clone(), &preferred);
    let ok = notices
        .blocking_send(Notice::Started {
            microphone: capture.is_some(),
            output: playback.is_some(),
        })
        .is_ok();
    let _ = started.send(ok);
    if !ok {
        return;
    }
    let mut monitor: Option<Stream> = None;
    loop {
        let next_microphone = controls.microphone_device();
        if next_microphone != microphone {
            microphone = next_microphone;
            drop(capture);
            capture = tagged_microphone(
                &host,
                tx.clone(),
                &microphone,
                noise.clone(),
                rtc_audio.clone(),
            );
        }
        let next_output = controls.output_device();
        if next_output != preferred {
            preferred = next_output;
            drop(playback);
            playback = output_stream(&host, mixer.clone(), controls.clone(), &preferred);
        }
        let enabled = controls.screen_audio.load(Ordering::Relaxed);
        if enabled {
            if monitor.is_none() {
                let device = controls.screen_audio_device();
                monitor = monitor_capture(&host, tx.clone(), &device);
            }
        } else if monitor.is_some() {
            monitor = None;
        }
        match stop.try_recv() {
            Ok(()) | Err(oneshot::error::TryRecvError::Closed) => break,
            Err(oneshot::error::TryRecvError::Empty) => {}
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    drop(capture);
    drop(playback);
    drop(monitor);
}

pub struct Relay {
    pub api: Api,
    pub session: Arc<Session>,
    pub pins: Arc<dyn Pins>,
    pub room: i64,
    pub ticket: String,
    pub controls: Arc<Controls>,
    pub control: mpsc::UnboundedSender<Command>,
    pub playback: Playback,
    pub video: mpsc::Receiver<video::Capture>,
    pub recipients: watch::Receiver<Vec<i64>>,
    pub output_device: String,
    pub microphone: String,
    pub screen_audio_device: String,
    pub noise_suppression: bool,
    /// Microphone frames forwarded to the optional WebRTC audio track.
    pub rtc_audio: Option<broadcast::Sender<Samples>>,
}

impl Relay {
    pub async fn run(mut self, notices: mpsc::Sender<Notice>, mut stop: oneshot::Receiver<()>) {
        let mut failures = 0u32;
        let result = loop {
            let attempt = tokio::select! {
                _ = &mut stop => return,
                result = self.connected(&notices) => result,
            };
            match attempt {
                Ok(()) => break Ok(()),
                Err(error)
                    if !matches!(
                        error,
                        belka_api::Error::Unauthorized
                            | belka_api::Error::Forbidden
                            | belka_api::Error::Totp
                            | belka_api::Error::Crypto(_)
                    ) && failures < 8
                        && !self.control.is_closed() =>
                {
                    // Media WebSocket can drop independently of the control
                    // socket (especially over Yggdrasil). Reconnect in place
                    // with the same voice ticket instead of tearing down the
                    // whole call/UI; playback keeps its jitter buffer.
                    failures += 1;
                    let delay = Duration::from_millis((250u64 << (failures - 1).min(4)).min(2500));
                    tokio::select! {
                        _ = &mut stop => return,
                        _ = time::sleep(delay) => {}
                    }
                }
                Err(error) => break Err(error),
            }
        };
        let _ = self.control.send(Command::VoiceActivity {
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
        let (out_tx, mut out_rx) = mpsc::channel::<Message>(16);
        let (video_tx, mut video_rx) = mpsc::channel::<Message>(2);
        let writer = tokio::spawn(async move {
            let mut tick = time::interval(Duration::from_millis(100));
            tick.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
            loop {
                tokio::select! {
                    biased;
                    message = out_rx.recv() => match message {
                        Some(message) => {
                            if wire_tx.send(message).await.is_err() {
                                break;
                            }
                        }
                        None => break,
                    },
                    message = video_rx.recv() => match message {
                        Some(message) => {
                            if wire_tx.send(message).await.is_err() { break; }
                        }
                        None => break,
                    },
                    _ = tick.tick() => {
                        if wire_tx.flush().await.is_err() {
                            break;
                        }
                    }
                }
            }
            let _ = wire_tx.close().await;
        });
        let (capture_tx, mut capture_rx) = mpsc::channel::<(u8, Frame)>(32);
        let (audio_lifetime, audio_stop) = oneshot::channel();
        let (started_tx, started_rx) = oneshot::channel();
        let audio_mixer = self.playback.clone();
        let audio_controls = self.controls.clone();
        let audio_notices = notices.clone();
        let preferred = self.output_device.clone();
        let microphone = self.microphone.clone();
        let noise_suppression = self.noise_suppression;
        let rtc_audio = self.rtc_audio.clone();
        tokio::task::spawn_blocking(move || {
            audio(
                capture_tx,
                audio_mixer,
                audio_controls,
                audio_stop,
                audio_notices,
                preferred,
                microphone,
                noise_suppression,
                rtc_audio,
                started_tx,
            )
        });
        if !matches!(started_rx.await, Ok(true)) {
            drop(audio_lifetime);
            drop(out_tx);
            drop(video_tx);
            let _ = writer.await;
            return Err(belka_api::Error::Socket);
        }
        let mut refresh = time::interval_at(
            time::Instant::now() + Duration::from_secs(2),
            Duration::from_secs(2),
        );
        refresh.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
        let mut media_peers: Option<Vec<(i64, bool)>> = None;
        let mut speaking = false;
        let mut last_loud: Option<Instant> = None;
        let mut last_screen_audio: Option<Instant> = None;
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
                            rgba,
                        });
                    }
                }
            }
        });
        let result: Result<(), belka_api::Error> = loop {
            tokio::select! {
                _ = notices.closed() => break Ok(()),
                _ = refresh.tick(), if !refreshing => {
                    next_keys.set(fetch_keys());
                    refreshing = true;
                }
                result = &mut next_keys, if refreshing => {
                    refreshing = false;
                    match result {
                        Ok(updated) => {
                            keys = updated;
                            self.playback.retain_sources(&keys);
                        }
                        Err(belka_api::Error::Crypto(error)) => break Err(error.into()),
                        Err(_) => {}
                    }
                }
                item = capture_rx.recv() => {
                    let Some((kind, frame)) = item else {
                        break Err(belka_api::Error::Socket);
                    };
                    let now = Instant::now();
                    if now.duration_since(frame.received) >= MAX_AGE { continue; }
                    if kind == 0 {
                        let gated = self.controls.microphone_blocked();
                        let peak = if gated {
                            0
                        } else {
                            frame.samples.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0)
                        };
                        if peak > 220 { last_loud = Some(now); }
                        let speaking_now = !gated
                            && last_loud.is_some_and(|t| now.duration_since(t) < Duration::from_millis(350));
                        if speaking != speaking_now {
                            speaking = speaking_now;
                            let _ = self.control.send(Command::VoiceActivity {
                                conversation_id: self.room,
                                speaking,
                            });
                        }
                        if gated { continue; }
                        let recipients = media_peers.clone().unwrap_or_else(|| self.recipients.borrow().iter().map(|id| (*id,false)).collect());
                        if recipients.is_empty() { continue; }
                        let samples = frame.samples;
                        queue_audio(&self.session, &keys, &recipients, self.room, self.session.id, 0, &samples, &out_tx)?;
                    } else if kind == 3 {
                        if !self.controls.screen_audio.load(Ordering::Relaxed) {
                            continue;
                        }
                        let recipients = media_peers.clone().unwrap_or_else(|| self.recipients.borrow().iter().map(|id| (*id,false)).collect());
                        if recipients.is_empty() { continue; }
                        if last_screen_audio.is_some_and(|t| now.duration_since(t) < Duration::from_millis(18)) {
                            continue;
                        }
                        last_screen_audio = Some(now);
                        queue_audio(&self.session, &keys, &recipients, self.room, self.session.id, 3, &frame.samples, &out_tx)?;
                    }
                }
                item = self.video.recv() => {
                    let Some(frame) = item else { continue; };
                    if frame.at.elapsed() >= MAX_AGE || !frame.active() { continue; }
                    let recipients = media_peers.clone().unwrap_or_else(|| self.recipients.borrow().iter().map(|id| (*id,false)).collect());
                    for (peer, _) in recipients {
                        let Some(key) = keys.get(&peer) else { continue; };
                        if frame.at.elapsed() >= MAX_AGE || !frame.active() { break; }
                        let packet = seal_media(
                            key,
                            self.room,
                            self.session.id,
                            peer,
                            frame.source.wire_kind(),
                            &frame.jpeg,
                        )?;
                        send_or_drop(&video_tx, Message::binary(packet))?;
                    }
                    if frame.active() {
                        let _ = image_tx.try_send((self.session.id, frame.source.wire_kind(), frame.at, frame.jpeg));
                    }
                }
                message = wire_rx.next() => match message {
                    Some(Ok(Message::Text(text))) if text.starts_with("peers:") => {
                        media_peers = Some(text[6..].split(',').filter_map(|entry| {
                            let (id, hq) = entry.split_once(':')?;
                            Some((id.parse::<i64>().ok()?, hq == "1"))
                        }).collect());
                    }
                    Some(Ok(Message::Binary(packet))) => {
                        let received = Instant::now();
                        let Some(id) = packet.get(..8).and_then(|b| <[u8; 8]>::try_from(b).ok()).map(i64::from_be_bytes) else { continue; };
                        let Some(key) = keys.get(&id) else { continue; };
                        let Ok((from, kind, data)) = open_media(key, self.room, self.session.id, &packet) else { continue; };
                        match kind {
                            0 | 3 => {
                                if let Some(samples) = voice_codec::decode(&data, kind) {
                                    self.playback.push(from, kind, Frame { received, samples });
                                }
                            }
                            1 | 2 => {
                                let _ = image_tx.try_send((from, kind, received, data));
                            }
                            _ => {}
                        }
                    }
                    Some(Ok(Message::Ping(_))) => {
                        // The dedicated writer flushes queued pongs on its next tick.
                    }
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break Err(belka_api::Error::Socket),
                    _ => {}
                }
            }
        };
        let _ = self.control.send(Command::VoiceActivity {
            conversation_id: self.room,
            speaking: false,
        });
        drop(audio_lifetime);
        drop(out_tx);
        drop(video_tx);
        let _ = writer.await;
        result
    }
}

fn send_or_drop(out_tx: &mpsc::Sender<Message>, message: Message) -> Result<(), belka_api::Error> {
    match out_tx.try_send(message) {
        Ok(()) | Err(mpsc::error::TrySendError::Full(_)) => Ok(()),
        Err(mpsc::error::TrySendError::Closed(_)) => Err(belka_api::Error::Socket),
    }
}

#[allow(clippy::too_many_arguments)]
fn queue_audio(
    _session: &Session,
    keys: &HashMap<i64, Zeroizing<[u8; 32]>>,
    recipients: &[(i64, bool)],
    room: i64,
    own_id: i64,
    kind: u8,
    samples: &Samples,
    out_tx: &mpsc::Sender<Message>,
) -> Result<(), belka_api::Error> {
    let full = voice_codec::encode(samples, kind);
    for &(peer, _) in recipients {
        let Some(key) = keys.get(&peer) else {
            continue;
        };
        let packet = seal_media(key, room, own_id, peer, kind, &full)?;
        send_or_drop(out_tx, Message::binary(packet))?;
    }
    Ok(())
}

async fn fetch_peers(
    api: &Api,
    session: &Session,
    pins: &dyn Pins,
    room: i64,
) -> Result<HashMap<i64, Zeroizing<[u8; 32]>>, belka_api::Error> {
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
    fn speech_leveler_boosts_voice_but_not_silence_and_limits_peaks() {
        let mut level = VoiceLevel::default();
        for _ in 0..50 {
            let mut quiet = [20i16; AUDIO_SAMPLES];
            level.process(&mut quiet, true);
            assert!(quiet.iter().all(|sample| sample.abs() <= 20));
        }
        let mut last = [0i16; AUDIO_SAMPLES];
        for _ in 0..50 {
            last = std::array::from_fn(|i| if i % 2 == 0 { 350 } else { -350 });
            level.process(&mut last, true);
        }
        assert!(last[100].abs() > 2100);
        let mut peak = [32767; AUDIO_SAMPLES];
        level.process(&mut peak, true);
        assert!(peak.iter().all(|sample| sample.unsigned_abs() <= 30000));
        for _ in 0..30 {
            last = [20; AUDIO_SAMPLES];
            level.process(&mut last, true);
        }
        assert!(last.iter().all(|sample| sample.abs() <= 20));
    }

    #[test]
    fn microphone_gate_honours_mute_deafen_admin_and_push_to_talk() {
        let controls = Controls::default();
        assert!(!controls.microphone_blocked());
        controls.push_to_talk.store(true, Ordering::Relaxed);
        assert!(controls.microphone_blocked());
        controls.ptt_held.store(true, Ordering::Relaxed);
        assert!(!controls.microphone_blocked());
        controls.muted.store(true, Ordering::Relaxed);
        assert!(controls.microphone_blocked());
        controls.muted.store(false, Ordering::Relaxed);
        controls.deafened.store(true, Ordering::Relaxed);
        assert!(controls.microphone_blocked());
        controls.deafened.store(false, Ordering::Relaxed);
        controls.admin_muted.store(true, Ordering::Relaxed);
        assert!(controls.microphone_blocked());
    }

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
        assert!((1..=12).contains(&queue.next(start)));
        for _ in 0..192 { queue.next(start); }
        assert_eq!(queue.next(start), 1200);
        let reconnected = start + Duration::from_secs(6);
        assert_eq!(queue.next(reconnected), 0);
        for step in 0..PRIME {
            let now = reconnected + Duration::from_millis(20 * step as u64);
            queue.push(Frame {
                received: now,
                samples: [-2300; AUDIO_SAMPLES],
            });
            let actual = queue.next(now);
            if step + 1 == PRIME { assert!((-13..=-11).contains(&actual)); } else { assert_eq!(actual, 0); }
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
        queue.next(now);
        assert_eq!(queue.playing.as_ref().unwrap().samples[0], 3);
    }

    #[test]
    fn fractional_resampling_preserves_continuous_signal() {
        let mut input = ResampleIn::new(48_000);
        let mut output = Vec::new();
        for index in 0..48_000 {
            let sample = (index as f32 / 48_000.0).sin();
            input.push(sample, |resampled| output.push(resampled));
        }
        assert!(output.len().abs_diff(24_000) <= 2);
        assert!(
            output
                .windows(2)
                .all(|pair| (pair[0] - pair[1]).abs() < 0.01)
        );

        let mut resampler = ResampleOut::new(48_000);
        let mut cursor = 0i16;
        let resampled: Vec<f32> = (0..48_000)
            .map(|_| {
                resampler.pull(|| {
                    let value = cursor;
                    cursor = cursor.wrapping_add(1);
                    value
                })
            })
            .collect();
        assert_eq!(resampled.len(), 48_000);
        assert!(resampled.iter().all(|sample| sample.is_finite()));
    }
}
