use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const CLEARNET: &str = "https://belka.djparkour.space";
pub const CONTEXT_PREFIX: &str = "Belka v1";
pub const PBKDF2_ITERATIONS: u32 = 600_000;
pub const MESSAGE_VERSION: u8 = 1;
pub const MAX_CIPHERTEXT: usize = 20_016;
pub const AUDIO_RATE: u32 = 24_000;
pub const AUDIO_SAMPLES: usize = 480;
pub const MAX_FRAME_AGE_MS: u64 = 150;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Network {
    #[default]
    Clear,
    Ygg,
}

#[derive(Clone, Deserialize)]
pub struct Instance {
    pub name: String,
    pub url: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Instances {
    pub clearnet: Vec<Instance>,
    pub ygg: Vec<Instance>,
}

#[derive(Serialize)]
pub struct Login<'a> {
    pub username: &'a str,
    pub login_secret: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub totp_code: Option<&'a str>,
}

#[derive(Serialize)]
pub struct Registration<'a> {
    pub username: &'a str,
    pub login_secret: &'a str,
    #[serde(flatten)]
    pub identity: &'a WrappedIdentity,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct WrappedIdentity {
    pub crypto_public_key: String,
    pub private_key_wrapped: String,
    pub key_salt: String,
    pub key_iv: String,
}

#[derive(Deserialize)]
pub struct Account {
    pub id: i64,
    pub username: String,
    pub token: String,
    #[serde(flatten)]
    pub identity: WrappedIdentity,
}

#[derive(Clone, Deserialize)]
pub struct Profile {
    pub id: i64,
    #[serde(default)]
    pub account_no: i64,
    pub username: String,
    pub display_name: String,
    pub avatar_emoji: String,
    #[serde(default)]
    pub crypto_public_key: Option<String>,
    #[serde(default)]
    pub bio: String,
    #[serde(default)]
    pub is_admin: bool,
    #[serde(default)]
    pub totp_enabled: bool,
    #[serde(default)]
    pub presence_status: String,
}

#[derive(Clone, Deserialize)]
pub struct Peer {
    pub user_id: i64,
    pub username: String,
    pub crypto_public_key: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Envelope {
    pub user_id: i64,
    pub iv: String,
    pub wrapped_key: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Payload {
    pub version: u8,
    pub iv: String,
    pub ciphertext: String,
    pub envelopes: Vec<Envelope>,
}

#[derive(Clone, Deserialize)]
pub struct Message {
    pub id: i64,
    pub conversation_id: i64,
    #[serde(flatten)]
    pub sender: Peer,
    pub display_name: String,
    pub avatar_emoji: String,
    pub payload: Payload,
    pub created_at: i64,
    #[serde(default)]
    pub reactions: Vec<Reaction>,
}

#[derive(Clone, Deserialize)]
pub struct Reaction {
    pub emoji: String,
    pub count: u64,
    #[serde(default, rename = "mine")]
    pub selected: bool,
}

#[derive(Clone, Deserialize)]
pub struct Conversation {
    pub id: i64,
    pub name: Option<String>,
    pub kind: String,
    #[serde(default)]
    pub unread: u64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Reply {
    pub id: i64,
    pub author: String,
    pub text: String,
}

#[derive(Serialize, Deserialize)]
pub struct ReplyMessage {
    pub belka_reply_v1: Reply,
    pub text: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct VoiceMessage {
    #[serde(rename = "belka-voice")]
    pub id: i64,
    pub dur: u64,
}

#[derive(Clone, Deserialize)]
pub struct Presence {
    pub user_id: i64,
    pub online: bool,
    pub status: String,
    pub raw_status: Option<String>,
}

#[derive(Clone, Deserialize)]
pub struct VoiceRoster {
    pub conversation_id: i64,
    pub users: Vec<i64>,
    pub media_ticket: String,
}

#[derive(Clone, Deserialize)]
pub struct VoiceUser {
    pub user_id: i64,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub display_name: String,
}

#[derive(Clone, Deserialize)]
pub struct CallEvent {
    #[serde(default)]
    pub conversation_id: i64,
    #[serde(alias = "id")]
    pub invite_id: Option<i64>,
    pub server_id: Option<i64>,
    pub voice_conversation_id: Option<i64>,
    pub inviter_name: Option<String>,
    pub channel_name: Option<String>,
    pub caller_name: Option<String>,
    pub title: Option<String>,
    pub message: Option<String>,
}

#[derive(Clone, Deserialize)]
pub struct Server {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub permissions: ServerPermissions,
}

#[derive(Clone, Default, Deserialize)]
pub struct ServerPermissions {
    #[serde(default)]
    pub manage_channels: bool,
}

#[derive(Clone, Deserialize)]
pub struct Channel {
    pub id: i64,
    pub name: String,
    pub kind: String,
}

#[derive(Clone, Deserialize)]
pub struct Member {
    pub user_id: i64,
    pub username: String,
    pub display_name: String,
    pub avatar_emoji: String,
}

#[derive(Clone, Deserialize)]
pub struct Friend {
    pub username: String,
    pub id: i64,
    pub display_name: String,
    pub avatar_emoji: String,
    pub presence_status: String,
}

#[derive(Clone, Deserialize)]
pub struct Invitation {
    #[serde(alias = "invite_id")]
    pub id: i64,
    #[serde(default, alias = "name", alias = "conversation_name")]
    pub display_name: String,
    #[serde(default)]
    pub inviter_name: String,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RtcConfig {
    pub message_limit: Option<usize>,
    pub media_transport: Option<String>,
    #[serde(default)]
    pub ice_servers: Vec<IceServer>,
}

#[derive(Clone, Deserialize)]
pub struct IceServer {
    pub urls: IceUrls,
    #[serde(default)]
    pub username: String,
    #[serde(default, alias = "credentialLongTerm")]
    pub credential: String,
}

#[derive(Clone, Deserialize)]
#[serde(untagged)]
pub enum IceUrls {
    Single(String),
    Multiple(Vec<String>),
}

#[derive(Clone, Deserialize)]
pub struct VoiceSignal {
    pub conversation_id: i64,
    pub from_user: i64,
    pub signal: Value,
}

#[derive(Clone, Deserialize)]
pub struct UpdateCheck {
    pub server_local: String,
    pub server_latest: Option<String>,
    pub server_update: bool,
    pub apk_local: Option<ApkVersion>,
    pub apk_latest: Option<ApkVersion>,
    #[serde(default)]
    pub apk_update: bool,
    #[serde(default, rename = "token")]
    pub github_token_configured: bool,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApkVersion {
    pub version_name: String,
    pub version_code: u64,
}

#[derive(Clone, Deserialize)]
pub struct ConversationEvent {
    pub conversation_id: i64,
}

#[derive(Clone, Deserialize)]
pub struct Speaking {
    pub conversation_id: i64,
    pub user_id: i64,
    pub speaking: bool,
}

#[derive(Clone, Deserialize)]
pub struct UserEvent {
    pub user_id: i64,
}

#[derive(Clone, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum Event {
    Message(Message),
    Presence(Presence),
    SessionsChanged(Value),
    SessionRevoked(Value),
    AccountDeleted(UserEvent),
    NicknameChanged(UserEvent),
    MessageReactions(ConversationEvent),
    MessageDeleted(ConversationEvent),
    HistoryReset(Value),
    MessageMuted(Value),
    VoiceDeleted(Value),
    FriendRequest(Value),
    FriendAccepted(Value),
    FriendDeclined(Value),
    FriendRemoved(Value),
    RoomInvite(Value),
    ConversationCreated(Value),
    ConversationDeleted(Value),
    ServerRosterChanged(Value),
    MemberRoleChanged(Value),
    ServerMembershipChanged(Value),
    ChannelCreated(Value),
    ChannelDeleted(Value),
    VoicePresence(Value),
    VoiceSpeaking(Speaking),
    VoiceRoster(VoiceRoster),
    VoiceUserJoined(ConversationEvent),
    VoiceUserLeft(ConversationEvent),
    VoiceReplaced(ConversationEvent),
    VoiceError(Value),
    VoiceSignal(VoiceSignal),
    CallIncoming(CallEvent),
    CallAvailable(CallEvent),
    CallAccepted(CallEvent),
    CallAcceptedElsewhere(CallEvent),
    CallMoved(CallEvent),
    CallBusy(CallEvent),
    CallError(CallEvent),
    CallDeclined(CallEvent),
    CallCancelled(CallEvent),
    CallEnded(CallEvent),
    CallLeft(CallEvent),
    CallInvite(CallEvent),
    CallInviteAccepted(CallEvent),
    #[serde(other)]
    Unknown,
}

// Client commands are flat on the wire, unlike server events.
#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    VoiceJoin {
        conversation_id: i64,
        muted: bool,
        deafened: bool,
    },
    VoiceLeave {
        conversation_id: i64,
    },
    VoiceControls {
        conversation_id: i64,
        muted: bool,
        deafened: bool,
    },
    VoiceActivity {
        conversation_id: i64,
        speaking: bool,
    },
    VoiceSignal {
        conversation_id: i64,
        target_user: i64,
        signal: Value,
    },
    CallInvite {
        conversation_id: i64,
    },
    CallAccept {
        conversation_id: i64,
    },
    CallDecline {
        conversation_id: i64,
    },
    CallCancel {
        conversation_id: i64,
    },
    CallEnd {
        conversation_id: i64,
    },
}
