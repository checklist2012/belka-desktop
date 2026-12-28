use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload as AadPayload},
};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use belka_protocol::{
    CONTEXT_PREFIX, Envelope, MAX_CIPHERTEXT, MESSAGE_VERSION, Message, PBKDF2_ITERATIONS, Payload,
    Peer, WrappedIdentity,
};
use hkdf::Hkdf;
use p256::{
    PublicKey, SecretKey,
    ecdh::diffie_hellman,
    elliptic_curve::sec1::ToEncodedPoint,
    pkcs8::{DecodePrivateKey, EncodePrivateKey},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Invalid encoding")]
    Encoding,
    #[error("Invalid encryption key")]
    Key,
    #[error("Could not obtain secure random bytes")]
    Random,
    #[error("Could not encrypt or authenticate the data")]
    Cipher,
    #[error("Invalid or incomplete conversation membership")]
    Membership,
    #[error("No key envelope for this account")]
    MissingEnvelope,
    #[error("Unsupported or invalid encrypted payload")]
    Payload,
    #[error("Message must contain between 1 and 20000 UTF-8 bytes")]
    Length,
    #[error("Key changed for {username}. Verify this fingerprint: {fingerprint}")]
    Pin {
        username: String,
        fingerprint: String,
    },
    #[error("Could not persist identity pin")]
    PinStore,
}

pub trait Pins: Send + Sync {
    /// Atomically inserts the first key or compares it with the existing pin.
    fn verify(&self, local: &str, peer: &Peer) -> Result<bool, Error>;
    /// Explicitly replaces a pinned key after the user has verified the new fingerprint.
    fn reset(&self, _local: &str, _peer: &Peer) -> Result<(), Error> {
        Ok(())
    }
}

pub struct Session {
    pub id: i64,
    pub username: String,
    pub public_key: String,
    secret: SecretKey,
}

fn context(values: &[Value]) -> Result<Vec<u8>, Error> {
    let mut fields = Vec::with_capacity(values.len() + 1);
    fields.push(json!(CONTEXT_PREFIX));
    fields.extend_from_slice(values);
    serde_json::to_vec(&fields).map_err(|_| Error::Encoding)
}

fn key_material(password: &str, fields: &[Value]) -> Result<Zeroizing<[u8; 32]>, Error> {
    let mut key = Zeroizing::new([0; 32]);
    pbkdf2::pbkdf2_hmac::<Sha256>(
        password.as_bytes(),
        &context(fields)?,
        PBKDF2_ITERATIONS,
        &mut *key,
    );
    Ok(key)
}

/// Random per-send identifier, independent of the encrypted message body.
pub fn message_request_id() -> Result<String, Error> {
    Ok(random::<16>()?.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn random<const N: usize>() -> Result<[u8; N], Error> {
    let mut value = [0; N];
    getrandom::fill(&mut value).map_err(|_| Error::Random)?;
    Ok(value)
}

fn decode(value: &str) -> Result<Vec<u8>, Error> {
    B64.decode(value).map_err(|_| Error::Encoding)
}

fn iv(value: &str) -> Result<[u8; 12], Error> {
    decode(value)?.try_into().map_err(|_| Error::Encoding)
}

fn seal(key: &[u8; 32], iv: &[u8; 12], bytes: &[u8], fields: &[Value]) -> Result<Vec<u8>, Error> {
    Aes256Gcm::new(key.into())
        .encrypt(
            &Nonce::from(*iv),
            AadPayload {
                msg: bytes,
                aad: &context(fields)?,
            },
        )
        .map_err(|_| Error::Cipher)
}

fn open(key: &[u8; 32], iv: &[u8; 12], bytes: &[u8], fields: &[Value]) -> Result<Vec<u8>, Error> {
    Aes256Gcm::new(key.into())
        .decrypt(
            &Nonce::from(*iv),
            AadPayload {
                msg: bytes,
                aad: &context(fields)?,
            },
        )
        .map_err(|_| Error::Cipher)
}

/// Belka 2.60 voice/file blob envelope: 12-byte nonce || AES-256-GCM ciphertext,
/// AAD = ["Belka v1", "blob-v1", kind]. The raw 32-byte key travels inside the
/// E2E-encrypted chat marker, so the server only stores opaque bytes.
pub fn seal_blob(kind: &str, bytes: &[u8]) -> Result<(Zeroizing<String>, Vec<u8>), Error> {
    let key = Zeroizing::new(random::<32>()?);
    let nonce = random::<12>()?;
    let ciphertext = seal(&key, &nonce, bytes, &[json!("blob-v1"), json!(kind)])?;
    let mut packet = Vec::with_capacity(12 + ciphertext.len());
    packet.extend_from_slice(&nonce);
    packet.extend_from_slice(&ciphertext);
    Ok((Zeroizing::new(B64.encode(&*key)), packet))
}

pub fn open_blob(kind: &str, encoded_key: &str, packet: &[u8]) -> Result<Vec<u8>, Error> {
    if packet.len() < 28 {
        return Err(Error::Payload);
    }
    let raw = Zeroizing::new(decode(encoded_key)?);
    let key: &[u8; 32] = raw.as_slice().try_into().map_err(|_| Error::Key)?;
    let nonce: &[u8; 12] = packet[..12].try_into().map_err(|_| Error::Payload)?;
    open(key, nonce, &packet[12..], &[json!("blob-v1"), json!(kind)])
}

pub fn login_secret(username: &str, password: &str) -> Result<Zeroizing<String>, Error> {
    Ok(Zeroizing::new(B64.encode(*key_material(
        password,
        &[json!("login"), json!(username)],
    )?)))
}

pub fn generate(username: &str, password: &str) -> Result<WrappedIdentity, Error> {
    let secret = loop {
        let candidate = Zeroizing::new(random::<32>()?);
        if let Ok(secret) = SecretKey::from_slice(&candidate[..]) {
            break secret;
        }
    };
    let public = B64.encode(secret.public_key().to_encoded_point(false));
    let pkcs8 = secret.to_pkcs8_der().map_err(|_| Error::Key)?;
    let salt = B64.encode(random::<16>()?);
    let iv = random::<12>()?;
    let key = key_material(password, &[json!("storage"), json!(username), json!(salt)])?;
    let wrapped = seal(
        &key,
        &iv,
        pkcs8.as_bytes(),
        &[json!("identity"), json!(username), json!(public)],
    )?;
    Ok(WrappedIdentity {
        crypto_public_key: public,
        private_key_wrapped: B64.encode(wrapped),
        key_salt: salt,
        key_iv: B64.encode(iv),
    })
}

pub fn fingerprint(public: &str) -> Result<String, Error> {
    let hash = Sha256::digest(decode(public)?);
    Ok(hash
        .chunks_exact(2)
        .map(|p| format!("{:02x}{:02x}", p[0], p[1]))
        .collect::<Vec<_>>()
        .join(" "))
}

impl Session {
    pub fn export_device_key(&self) -> Result<Zeroizing<Vec<u8>>, Error> {
        let der = self.secret.to_pkcs8_der().map_err(|_| Error::Key)?;
        Ok(Zeroizing::new(der.as_bytes().to_vec()))
    }

    pub fn unlock(
        id: i64,
        username: String,
        identity: WrappedIdentity,
        password: &str,
    ) -> Result<Self, Error> {
        let public = identity.crypto_public_key;
        let key = key_material(
            password,
            &[json!("storage"), json!(username), json!(identity.key_salt)],
        )?;
        let der = Zeroizing::new(open(
            &key,
            &iv(&identity.key_iv)?,
            &decode(&identity.private_key_wrapped)?,
            &[json!("identity"), json!(username), json!(public)],
        )?);
        Self::from_device_key(id, username, public, &der)
    }

    pub fn from_device_key(
        id: i64,
        username: String,
        public: String,
        der: &[u8],
    ) -> Result<Self, Error> {
        let secret = SecretKey::from_pkcs8_der(der).map_err(|_| Error::Key)?;
        if B64.encode(secret.public_key().to_encoded_point(false)) != public {
            return Err(Error::Key);
        }
        Ok(Self {
            id,
            username,
            public_key: public,
            secret,
        })
    }

    pub fn pair_key(&self, pins: &dyn Pins, peer: &Peer) -> Result<Zeroizing<[u8; 32]>, Error> {
        let bytes = decode(&peer.crypto_public_key)?;
        if bytes.len() != 65 || bytes[0] != 4 {
            return Err(Error::Key);
        }
        let remote = PublicKey::from_sec1_bytes(&bytes).map_err(|_| Error::Key)?;
        let self_matches = peer.user_id != self.id
            || (peer.username == self.username && peer.crypto_public_key == self.public_key);
        if !self_matches || !pins.verify(&self.username, peer)? {
            return Err(Error::Pin {
                username: peer.username.clone(),
                fingerprint: fingerprint(&peer.crypto_public_key)?,
            });
        }
        let shared = diffie_hellman(self.secret.to_nonzero_scalar(), remote.as_affine());
        let hkdf =
            Hkdf::<Sha256>::new(Some(&context(&[json!("pair")])?), shared.raw_secret_bytes());
        let info = context(&[
            json!(self.id.min(peer.user_id)),
            json!(self.id.max(peer.user_id)),
        ])?;
        let mut key = Zeroizing::new([0; 32]);
        hkdf.expand(&info, &mut *key).map_err(|_| Error::Key)?;
        Ok(key)
    }

    pub fn encrypt(
        &self,
        pins: &dyn Pins,
        room: i64,
        text: &str,
        peers: &[Peer],
    ) -> Result<Payload, Error> {
        if !(1..=MAX_CIPHERTEXT - 16).contains(&text.len()) {
            return Err(Error::Length);
        }
        let mut peers: Vec<_> = peers.iter().collect();
        peers.sort_unstable_by_key(|peer| peer.user_id);
        if !(1..=64).contains(&peers.len())
            || !peers.iter().any(|p| p.user_id == self.id)
            || peers.windows(2).any(|p| p[0].user_id == p[1].user_id)
        {
            return Err(Error::Membership);
        }
        let key = Zeroizing::new(random::<32>()?);
        let nonce = random::<12>()?;
        let iv = B64.encode(nonce);
        let ciphertext = seal(
            &key,
            &nonce,
            text.as_bytes(),
            &[json!("message"), json!(room), json!(self.id), json!(iv)],
        )?;
        let envelopes = peers
            .into_iter()
            .map(|peer| {
                let pair = self.pair_key(pins, peer)?;
                let nonce = random::<12>()?;
                let wrapped = seal(
                    &pair,
                    &nonce,
                    &key[..],
                    &[
                        json!("envelope"),
                        json!(room),
                        json!(self.id),
                        json!(iv),
                        json!(peer.user_id),
                    ],
                )?;
                Ok(Envelope {
                    user_id: peer.user_id,
                    iv: B64.encode(nonce),
                    wrapped_key: B64.encode(wrapped),
                })
            })
            .collect::<Result<_, Error>>()?;
        Ok(Payload {
            version: MESSAGE_VERSION,
            iv,
            ciphertext: B64.encode(ciphertext),
            envelopes,
        })
    }

    pub fn decrypt(&self, pins: &dyn Pins, message: &Message) -> Result<String, Error> {
        let payload = &message.payload;
        if payload.version != MESSAGE_VERSION {
            return Err(Error::Payload);
        }
        let envelope = payload
            .envelopes
            .iter()
            .find(|e| e.user_id == self.id)
            .ok_or(Error::MissingEnvelope)?;
        let pair = self.pair_key(pins, &message.sender)?;
        let sender = message.sender.user_id;
        let room = message.conversation_id;
        let key = Zeroizing::new(open(
            &pair,
            &iv(&envelope.iv)?,
            &decode(&envelope.wrapped_key)?,
            &[
                json!("envelope"),
                json!(room),
                json!(sender),
                json!(payload.iv),
                json!(self.id),
            ],
        )?);
        let key = <&[u8; 32]>::try_from(&key[..]).map_err(|_| Error::Key)?;
        let plaintext = open(
            key,
            &iv(&payload.iv)?,
            &decode(&payload.ciphertext)?,
            &[
                json!("message"),
                json!(room),
                json!(sender),
                json!(payload.iv),
            ],
        )?;
        String::from_utf8(plaintext).map_err(|_| Error::Encoding)
    }
}

pub fn seal_media(
    key: &[u8; 32],
    room: i64,
    from: i64,
    to: i64,
    kind: u8,
    data: &[u8],
) -> Result<Vec<u8>, Error> {
    let nonce = random::<12>()?;
    let mut frame = Vec::with_capacity(37 + data.len());
    frame.extend_from_slice(&to.to_be_bytes());
    frame.push(kind);
    frame.extend_from_slice(&nonce);
    frame.extend_from_slice(&seal(
        key,
        &nonce,
        data,
        &[
            json!("call-media"),
            json!(room),
            json!(from),
            json!(to),
            json!(kind),
        ],
    )?);
    Ok(frame)
}

pub fn open_media(
    key: &[u8; 32],
    room: i64,
    to: i64,
    frame: &[u8],
) -> Result<(i64, u8, Vec<u8>), Error> {
    if !(38..=55 * 1024 + 37).contains(&frame.len()) || frame[8] > 3 {
        return Err(Error::Payload);
    }
    let from = i64::from_be_bytes(frame[..8].try_into().map_err(|_| Error::Payload)?);
    let kind = frame[8];
    let nonce = frame[9..21].try_into().map_err(|_| Error::Payload)?;
    let data = open(
        key,
        nonce,
        &frame[21..],
        &[
            json!("call-media"),
            json!(room),
            json!(from),
            json!(to),
            json!(kind),
        ],
    )?;
    Ok((from, kind, data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_blob_matches_web_crypto_aad() {
        // Vector produced by Belka WebCrypto (`crypto.js` sealBlob with
        // AAD ["Belka v1", "blob-v1", "voice"]) for fixed key/iv/plaintext.
        let key = B64.encode((1u8..=32).collect::<Vec<_>>());
        let hex = "101112131415161718191a1bfd8cdd4ba60f79d63f150bdac1ef0518744d522ff616562291";
        let packet: Vec<u8> = hex
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect();
        assert_eq!(
            open_blob("voice", &key, &packet).unwrap(),
            b"OggS-test".to_vec()
        );
        assert!(open_blob("file", &key, &packet).is_err());
    }

    #[test]
    fn voice_blob_roundtrip() {
        let (key, packet) = seal_blob("voice", b"OggS opus").unwrap();
        assert_eq!(packet.len(), 12 + 9 + 16);
        assert_eq!(open_blob("voice", &key, &packet).unwrap(), b"OggS opus");
    }
}
