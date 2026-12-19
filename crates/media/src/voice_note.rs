use std::{io::Cursor, time::Duration};

use ogg::{PacketWriteEndInfo, PacketWriter};
use symphonia::{
    core::{
        codecs::CODEC_TYPE_OPUS, formats::FormatOptions, io::MediaSourceStream,
        meta::MetadataOptions, probe::Hint,
    },
    default::get_probe,
};
use tokio::{
    sync::{mpsc, oneshot},
    time,
};

use crate::{AUDIO_RATE, AUDIO_SAMPLES, Frame, Samples, microphone};

const MAX_FRAMES: usize = 30 * 50;

pub struct VoiceNote {
    pub ogg: Vec<u8>,
    pub seconds: u64,
}

#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error("Microphone unavailable")]
    Microphone,
    #[error("Could not encode the voice message")]
    Encoding,
}

/// Dropping the decision or sending false discards all accumulated samples.
pub async fn record(mut decision: oneshot::Receiver<bool>) -> Result<Option<VoiceNote>, Error> {
    let (capture, mut frames) = mpsc::channel::<Frame>(10);
    let (keep_open, stop) = oneshot::channel::<()>();
    let worker = tokio::task::spawn_blocking(move || {
        let Some(_stream) = microphone(&cpal::default_host(), capture) else {
            return;
        };
        let _ = stop.blocking_recv();
    });
    let mut buffer = Vec::new();
    let mut idle = Box::pin(time::sleep(Duration::from_secs(3)));
    let keep = loop {
        tokio::select! {
            outcome = &mut decision => break outcome.unwrap_or(false),
            frame = frames.recv() => {
                let Some(frame) = frame else { return Err(Error::Microphone); };
                buffer.push(frame.samples);
                idle.as_mut().reset(time::Instant::now() + Duration::from_secs(3));
                if buffer.len() == MAX_FRAMES { break true; }
            }
            _ = &mut idle => return Err(Error::Microphone),
        }
    };
    drop(keep_open);
    let _ = worker.await;
    if !keep || buffer.len() < 5 {
        return Ok(None);
    }
    tokio::task::spawn_blocking(move || encode(&buffer))
        .await
        .map_err(|_| Error::Encoding)?
        .map(Some)
}

fn encode(frames: &[Samples]) -> Result<VoiceNote, Error> {
    let mut encoder = opus::Encoder::new(AUDIO_RATE, opus::Channels::Mono, opus::Application::Voip)
        .map_err(|_| Error::Encoding)?;
    let preskip = u16::try_from(2 * encoder.get_lookahead().map_err(|_| Error::Encoding)?)
        .map_err(|_| Error::Encoding)?;
    let mut header = b"OpusHead\x01\x01".to_vec();
    header.extend_from_slice(&preskip.to_le_bytes());
    header.extend_from_slice(&AUDIO_RATE.to_le_bytes());
    header.extend_from_slice(&[0, 0, 0]);
    let mut comments = b"OpusTags".to_vec();
    let vendor = b"Belka Desktop";
    comments.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
    comments.extend_from_slice(vendor);
    comments.extend_from_slice(&0u32.to_le_bytes());
    let mut writer = PacketWriter::new(Vec::new());
    let serial = 1;
    writer
        .write_packet(header, serial, PacketWriteEndInfo::EndPage, 0)
        .map_err(|_| Error::Encoding)?;
    writer
        .write_packet(comments, serial, PacketWriteEndInfo::EndPage, 0)
        .map_err(|_| Error::Encoding)?;
    let mut packet = [0; 1024];
    let silence = [0; AUDIO_SAMPLES];
    let audio_granule = (frames.len() * AUDIO_SAMPLES * 2) as u64;
    for (index, frame) in frames.iter().chain(std::iter::once(&silence)).enumerate() {
        let size = encoder
            .encode(frame, &mut packet)
            .map_err(|_| Error::Encoding)?;
        let end = index == frames.len();
        let granule = if end {
            audio_granule + u64::from(preskip)
        } else {
            ((index + 1) * AUDIO_SAMPLES * 2) as u64
        };
        writer
            .write_packet(
                packet[..size].to_vec(),
                serial,
                if end {
                    PacketWriteEndInfo::EndStream
                } else {
                    PacketWriteEndInfo::NormalPacket
                },
                granule,
            )
            .map_err(|_| Error::Encoding)?;
    }
    Ok(VoiceNote {
        ogg: writer.into_inner(),
        seconds: (frames.len() as u64).div_ceil(50).min(30),
    })
}

pub(crate) fn decode_webm_opus(bytes: &[u8]) -> Option<Vec<i16>> {
    if !bytes.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) || bytes.len() > 1_000_000 {
        return None;
    }
    let stream = MediaSourceStream::new(Box::new(Cursor::new(bytes.to_vec())), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("webm");
    let mut probe = get_probe()
        .format(
            &hint,
            stream,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .ok()?
        .format;
    let track = probe
        .tracks()
        .iter()
        .find(|track| track.codec_params.codec == CODEC_TYPE_OPUS)?
        .id;
    let mut decoder = opus::Decoder::new(AUDIO_RATE, opus::Channels::Mono).ok()?;
    let mut buffer = [0; 2880];
    let mut pcm = Vec::new();
    while let Ok(packet) = probe.next_packet() {
        if packet.track_id() != track {
            continue;
        }
        if pcm.len() >= (AUDIO_RATE * 60) as usize {
            return None;
        }
        let count = decoder.decode(packet.buf(), &mut buffer, false).ok()?;
        pcm.extend_from_slice(&buffer[..count]);
    }
    if pcm.is_empty() { None } else { Some(pcm) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_web_compatible_ogg_opus() {
        let input: Samples = std::array::from_fn(|i| ((i as f32 * 0.118).sin() * 5000.0) as i16);
        let voice = encode(&[input; 10]).unwrap();
        assert_eq!(voice.seconds, 1);
        assert!(voice.ogg.starts_with(b"OggS"));
        let decoded = crate::decode_ogg_opus(&voice.ogg).unwrap();
        assert!(decoded.iter().any(|sample| sample.unsigned_abs() > 1000));
    }
}
