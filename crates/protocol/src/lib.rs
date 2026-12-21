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

#[derive(Clone, Serialize, Deserialize)]
pub struct Instance {
    pub name: String,
    pub url: String,
}

#[derive(Default, Serialize, Deserialize)]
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

#[derive(Clone, Default, Deserialize, Serialize)]
pub struct SharedServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
}

#[derive(Clone, Default, Deserialize, Serialize)]
pub struct ProfileRole {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub color: Option<String>,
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
    #[serde(default)]
    pub badge: Option<String>,
    #[serde(default)]
    pub badge_url: String,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub blocked_by_me: bool,
    #[serde(default)]
    pub viewer_is_admin: bool,
    #[serde(default)]
    pub role: Option<ProfileRole>,
    #[serde(default)]
    pub shared_servers: Vec<SharedServer>,
    #[serde(default)]
    pub dm_policy: String,
}

#[derive(Clone, Deserialize)]
pub struct Peer {
    pub user_id: i64,
    pub username: String,
    pub crypto_public_key: String,
    #[serde(default)]
    pub avatar_emoji: String,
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

#[derive(Clone, Deserialize, Serialize)]
pub struct SystemMessage {
    pub kind: String,
    pub status: String,
    #[serde(default)]
    pub duration: i64,
    #[serde(default)]
    pub caller_id: i64,
    #[serde(default)]
    pub caller_name: String,
    #[serde(default)]
    pub group: bool,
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
    /// Role color of the sender in the current server context (optional).
    #[serde(default)]
    pub role_color: Option<String>,
    /// Badge list joined with '+' (optional).
    #[serde(default)]
    pub badge: Option<String>,
    /// Server-side embedded system message (call missed/ended).
    #[serde(default)]
    pub system: Option<SystemMessage>,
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
    #[serde(default)]
    pub updated_at: i64,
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

#[derive(Clone, Default, Deserialize)]
pub struct VoiceUser {
    #[serde(default)]
    pub user_id: i64,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub avatar_emoji: String,
    #[serde(default)]
    pub badge: Option<String>,
    #[serde(default)]
    pub admin_muted: bool,
    #[serde(default)]
    pub self_muted: bool,
    #[serde(default)]
    pub deafened: bool,
    #[serde(default)]
    pub speaking: bool,
    #[serde(default)]
    pub reconnecting: bool,
}

#[derive(Clone, Default, Deserialize)]
pub struct VoicePresence {
    #[serde(default)]
    pub conversation_id: i64,
    #[serde(default)]
    pub members: Vec<VoiceUser>,
}

#[derive(Clone, Default, Deserialize)]
pub struct CallEvent {
    #[serde(default)]
    pub conversation_id: i64,
    #[serde(default, alias = "id")]
    pub invite_id: Option<i64>,
    #[serde(default)]
    pub server_id: Option<i64>,
    #[serde(default)]
    pub voice_conversation_id: Option<i64>,
    #[serde(default)]
    pub inviter_name: Option<String>,
    #[serde(default)]
    pub channel_name: Option<String>,
    #[serde(default)]
    pub caller_name: Option<String>,
    #[serde(default)]
    pub caller_id: Option<i64>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub group: bool,
    #[serde(default)]
    pub previous_id: Option<i64>,
    #[serde(default)]
    pub from_user: Option<i64>,
    #[serde(default)]
    pub user_id: Option<i64>,
    #[serde(default)]
    pub action: Option<String>,
}

#[derive(Clone, Deserialize)]
pub struct Server {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub owner_id: i64,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub channel_id: i64,
    #[serde(default)]
    pub member_count: i64,
    #[serde(default)]
    pub permissions: ServerPermissions,
}

#[derive(Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct ServerPermissions {
    #[serde(default)]
    pub manage_channels: bool,
    #[serde(default)]
    pub manage_roles: bool,
    #[serde(default)]
    pub invite: bool,
    #[serde(default)]
    pub manage_server: bool,
    #[serde(default)]
    pub kick: bool,
    #[serde(default)]
    pub ban: bool,
    #[serde(default)]
    pub send_messages: bool,
    #[serde(default)]
    pub join_voice: bool,
}

impl ServerPermissions {
    pub fn can_grant(&self, desired: &Self) -> bool {
        (!desired.manage_server || self.manage_server)
            && (!desired.manage_roles || self.manage_roles)
            && (!desired.manage_channels || self.manage_channels)
            && (!desired.invite || self.invite)
            && (!desired.kick || self.kick)
            && (!desired.ban || self.ban)
            && (!desired.send_messages || self.send_messages)
            && (!desired.join_voice || self.join_voice)
    }
}

#[derive(Clone, Deserialize)]
pub struct Channel {
    pub id: i64,
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub voice_members: Vec<VoiceUser>,
}

#[derive(Clone, Default, Deserialize)]
pub struct Member {
    #[serde(default)]
    pub user_id: i64,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub avatar_emoji: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub role_id: Option<i64>,
    #[serde(default)]
    pub role_name: Option<String>,
    #[serde(default)]
    pub role_color: Option<String>,
    #[serde(default)]
    pub rank: i64,
    #[serde(default)]
    pub badge: Option<String>,
    #[serde(default)]
    pub presence_status: String,
    #[serde(default)]
    pub online: bool,
}

#[derive(Clone, Deserialize)]
pub struct Friend {
    pub username: String,
    pub id: i64,
    pub display_name: String,
    pub avatar_emoji: String,
    pub presence_status: String,
    #[serde(default)]
    pub online: bool,
}

#[derive(Clone, Deserialize)]
pub struct Invitation {
    #[serde(default, alias = "invite_id")]
    pub id: i64,
    #[serde(default)]
    pub from_user: i64,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub avatar_emoji: String,
    #[serde(default, alias = "name", alias = "conversation_name")]
    pub display_name: String,
    #[serde(default)]
    pub inviter_name: String,
    #[serde(default)]
    pub server_id: Option<i64>,
    #[serde(default)]
    pub server_name: Option<String>,
    #[serde(default)]
    pub channel_name: Option<String>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RtcConfig {
    pub message_limit: Option<usize>,
    pub media_transport: Option<String>,
    #[serde(default)]
    pub ice_servers: Vec<IceServer>,
    #[serde(default)]
    pub voice_capacity: Option<u64>,
    #[serde(default)]
    pub weekly_history: Option<bool>,
    #[serde(default)]
    pub group_capacity: Option<u64>,
    #[serde(default)]
    pub history_limit: Option<u64>,
    #[serde(default)]
    pub text_channels_limit: Option<u64>,
    #[serde(default)]
    pub voice_channels_limit: Option<u64>,
    #[serde(default)]
    pub auto_update: Option<bool>,
    #[serde(default)]
    pub bridge_web_rtc_to_ws: Option<bool>,
}

impl RtcConfig {
    pub fn limit(&self) -> usize {
        self.message_limit.unwrap_or(500)
    }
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
    #[serde(default)]
    pub conversation_id: i64,
    #[serde(default)]
    pub from_user: i64,
    #[serde(default)]
    pub target_user: Option<i64>,
    pub signal: Value,
}

#[derive(Clone, Default, Deserialize)]
pub struct UpdateCheck {
    #[serde(default)]
    pub server_local: String,
    #[serde(default)]
    pub server_latest: Option<String>,
    #[serde(default)]
    pub server_update: bool,
    #[serde(default)]
    pub apk_local: Option<ApkVersion>,
    #[serde(default)]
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

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AndroidUpdateInfo {
    #[serde(default)]
    pub version_code: u64,
    #[serde(default)]
    pub version_name: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub sha256: String,
}

#[derive(Clone, Deserialize)]
pub struct Speaking {
    pub conversation_id: i64,
    pub user_id: i64,
    pub speaking: bool,
}

#[derive(Clone, Deserialize)]
pub struct VoiceDeleted {
    #[serde(default)]
    pub voice_id: Option<i64>,
    #[serde(default)]
    pub message_id: Option<i64>,
}

#[derive(Clone, Default, Deserialize)]
pub struct ConversationEvent {
    #[serde(default)]
    pub conversation_id: i64,
}

#[derive(Clone, Default, Deserialize)]
pub struct MessageEvent {
    #[serde(default)]
    pub conversation_id: i64,
    #[serde(default)]
    pub message_id: Option<i64>,
    #[serde(default)]
    pub voice_id: Option<i64>,
}

#[derive(Clone, Default, Deserialize)]
pub struct HistoryResetEvent {
    #[serde(default)]
    pub conversation_id: Option<i64>,
    #[serde(default)]
    pub first_id: i64,
    #[serde(default)]
    pub weekly: bool,
}

#[derive(Clone, Deserialize)]
pub struct MessageMutedEvent {
    #[serde(default)]
    pub seconds: u64,
}

#[derive(Clone, Default, Deserialize)]
pub struct NicknameChangedEvent {
    #[serde(default)]
    pub user_id: i64,
    #[serde(default)]
    pub nickname: String,
}

#[derive(Clone, Default, Deserialize)]
pub struct AccountDeletedEvent {
    #[serde(default)]
    pub user_id: i64,
    #[serde(default)]
    pub conversation_ids: Vec<i64>,
    #[serde(default)]
    pub server_ids: Vec<i64>,
}

#[derive(Clone, Default, Deserialize)]
pub struct VoiceReplacedEvent {
    #[serde(default)]
    pub conversation_id: i64,
    #[serde(default)]
    pub socket_id: Option<u64>,
}

#[derive(Clone, Default, Deserialize)]
pub struct VoiceUserEvent {
    #[serde(default)]
    pub conversation_id: i64,
    #[serde(default)]
    pub user_id: i64,
}

#[derive(Clone, Default, Deserialize)]
pub struct VoiceReactionEvent {
    #[serde(default)]
    pub conversation_id: i64,
    #[serde(default)]
    pub from_user: i64,
    #[serde(default)]
    pub emoji: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub kind: String,
}

#[derive(Clone, Default, Deserialize)]
pub struct AdminGrantedEvent {
    #[serde(default)]
    pub user_id: i64,
    #[serde(default)]
    pub username: String,
}

#[derive(Clone, Default, Deserialize)]
pub struct BadgeReviewedEvent {
    #[serde(default)]
    pub approved: bool,
    #[serde(default)]
    pub kind: String,
}

#[derive(Clone, Default, Deserialize)]
pub struct BadgeChangedEvent {
    #[serde(default)]
    pub user_id: i64,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub badge: Option<String>,
}

#[derive(Clone, Default, Deserialize)]
pub struct RoomsEvent {
    #[serde(default)]
    pub server_id: Option<i64>,
    #[serde(default)]
    pub id: Option<i64>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
pub struct PatchNote {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub body: String,
}

#[derive(Clone, Default, Deserialize)]
pub struct PublicServer {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub owner_id: i64,
    #[serde(default)]
    pub owner_name: String,
    #[serde(default)]
    pub member_count: i64,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub joined: bool,
}

#[derive(Clone, Default, Deserialize)]
pub struct InvitePreview {
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub server_id: i64,
    #[serde(default)]
    pub server_name: String,
    #[serde(default)]
    pub member_count: i64,
    #[serde(default)]
    pub expires_at: Option<i64>,
    #[serde(default)]
    pub uses_left: Option<i64>,
}

#[derive(Clone, Default, Deserialize)]
pub struct DonationInfo {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub links: Option<Value>,
}

#[derive(Clone, Default, Deserialize)]
pub struct ServerRole {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub rank: i64,
    #[serde(default)]
    pub permissions: ServerPermissions,
}

#[derive(Clone, Default, Deserialize, Serialize)]
pub struct AdminSettings {
    #[serde(default)]
    pub message_limit: i64,
    #[serde(default)]
    pub history_limit: i64,
    #[serde(default)]
    pub weekly_clean: bool,
    #[serde(default = "default_true")]
    pub auto_update: bool,
    #[serde(default)]
    pub text_channels_limit: i64,
    #[serde(default)]
    pub voice_channels_limit: i64,
    #[serde(default)]
    pub voice_room_limit: i64,
    #[serde(default)]
    pub group_limit: i64,
    #[serde(default)]
    pub voice_message_limit: i64,
    #[serde(default)]
    pub media_transport: String,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Default, Deserialize)]
pub struct PublicStats {
    #[serde(default)]
    pub users: i64,
    #[serde(default)]
    pub servers: i64,
    #[serde(default)]
    pub messages: i64,
}

#[derive(Clone, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum Event {
    Message(Message),
    Presence(Presence),
    SessionsChanged(Value),
    SessionRevoked(Value),
    AccountDeleted(AccountDeletedEvent),
    NicknameChanged(NicknameChangedEvent),
    MessageReactions(MessageEvent),
    MessageDeleted(MessageEvent),
    HistoryReset(HistoryResetEvent),
    MessageMuted(MessageMutedEvent),
    VoiceDeleted(VoiceDeleted),
    FriendRequest(Value),
    FriendAccepted(Value),
    FriendDeclined(Value),
    FriendRemoved(Value),
    RoomInvite(Value),
    ConversationCreated(Value),
    ConversationDeleted(MessageEvent),
    ServerRosterChanged(Value),
    MemberRoleChanged(Value),
    ServerMembershipChanged(Value),
    ChannelCreated(Value),
    ChannelDeleted(RoomsEvent),
    VoicePresence(VoicePresence),
    VoiceSpeaking(Speaking),
    VoiceRoster(VoiceRoster),
    VoiceUserJoined(VoiceUserEvent),
    VoiceUserLeft(VoiceUserEvent),
    VoiceReplaced(VoiceReplacedEvent),
    VoiceError(Value),
    VoiceSignal(VoiceSignal),
    VoiceReaction(VoiceReactionEvent),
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
    AdminGranted(AdminGrantedEvent),
    BadgeReviewed(BadgeReviewedEvent),
    BadgeChanged(BadgeChangedEvent),
    WatchChanged(Value),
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
    VoiceReaction {
        conversation_id: i64,
        emoji: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        color: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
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
    CallJoin {
        conversation_id: i64,
    },
    CallAdd {
        conversation_id: i64,
        username: String,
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

#[cfg(test)]
mod tests {
    use super::ServerPermissions;

    #[test]
    fn role_permissions_can_only_grant_what_the_actor_holds() {
        let manager = ServerPermissions {
            manage_roles: true,
            manage_channels: true,
            send_messages: true,
            join_voice: true,
            ..ServerPermissions::default()
        };
        let allowed = ServerPermissions {
            manage_channels: true,
            send_messages: true,
            ..ServerPermissions::default()
        };
        let forbidden = ServerPermissions {
            manage_server: true,
            ..ServerPermissions::default()
        };
        assert!(manager.can_grant(&allowed));
        assert!(!manager.can_grant(&forbidden));

        let owner = ServerPermissions {
            manage_server: true,
            manage_roles: true,
            manage_channels: true,
            invite: true,
            kick: true,
            ban: true,
            send_messages: true,
            join_voice: true,
        };
        assert!(owner.can_grant(&owner));
    }
}
