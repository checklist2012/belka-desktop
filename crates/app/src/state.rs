use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::PathBuf,
    sync::{atomic::Ordering, Arc, Mutex},
    time::{Duration, Instant},
};

use belka_api::{post_empty, Api, Link, Update};
use chrono::{DateTime, Local};
use belka_crypto::{Pins, Session};
use belka_media::{video, Controls, Notice, Relay};
use belka_protocol::{
    AdminSettings, CallEvent, Channel, Command, Conversation, Event, Friend, Instance, Invitation,
    Member, Message, Network, Peer, Presence, Profile, PublicStats, Reply, ReplyMessage, RtcConfig,
    Server, ServerPermissions, SystemMessage, UpdateCheck, VoiceMessage, VoiceRoster, VoiceSignal,
};
use iced::{event, keyboard, widget::scrollable, window, Subscription, Task};
use serde_json::{json, Value};
use tokio::sync::{broadcast, mpsc, oneshot, watch};
use zeroize::Zeroizing;

use crate::{
    connection::{self, Discovery, Prepared},
    store::{self, InstancePins, Settings, Store},
    text::Language,
    ygg,
};

const RING: &[u8] = include_bytes!("../../../assets/ring.ogg");
const NOTIFICATION: &[u8] = include_bytes!("../../../assets/notif.ogg");

pub struct Online {
    api: Api,
    session: Arc<Session>,
    pins: Arc<dyn Pins>,
    saved: bool,
}

pub enum Startup {
    Choose,
    Preparing(&'static str),
    Restoring,
    Ready,
    Failed(&'static str),
}

#[derive(Clone)]
pub struct FileCard {
    pub name: String,
    pub size: String,
    pub url: String,
    pub previewable: bool,
}

pub(crate) fn format_stamp(timestamp: i64) -> String {
    if timestamp <= 0 {
        return String::new();
    }
    DateTime::from_timestamp(timestamp, 0)
        .map(|time| {
            time.with_timezone(&Local)
                .format("%d.%m.%y %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

const PREVIEW_EXT: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "avif", "svg", "mp4", "webm", "mov", "mp3", "wav", "ogg",
    "opus", "pdf", "txt",
];

fn is_gofile(url: &url::Url) -> bool {
    url.host_str()
        .is_some_and(|host| host == "gofile.io" || host.ends_with(".gofile.io"))
}

pub fn file_card(text: &str) -> Option<FileCard> {
    let raw = text
        .split(|c: char| c.is_whitespace() || c == '<' || c == '>')
        .find(|part| part.starts_with("http://") || part.starts_with("https://"))?
        .trim_end_matches(['.', ',', ')', ';']);
    let url = url::Url::parse(raw).ok()?;
    if !matches!(url.scheme(), "https" | "http")
        || !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let marker = text.split('\n').find(|line| line.starts_with('📎'));
    if marker.is_none() && !is_gofile(&url) {
        return None;
    }
    let mut name = String::new();
    let mut size = String::new();
    if let Some(marker) = marker {
        let cleaned = marker
            .trim_start_matches('📎')
            .trim_start()
            .strip_prefix("Файл:")
            .unwrap_or_else(|| marker.trim_start_matches('📎').trim_start())
            .trim();
        if let Some(open) = cleaned.rfind(" (") {
            if cleaned.ends_with(')') {
                name = cleaned[..open].to_owned();
                size = cleaned[open + 2..cleaned.len() - 1].to_owned();
            }
        }
        if name.is_empty() {
            name = cleaned.to_owned();
        }
    }
    if name.is_empty() {
        name = url
            .path_segments()
            .and_then(|mut parts| parts.next_back())
            .filter(|part| !part.is_empty())
            .map(|part| percent_decode(part))
            .unwrap_or_else(|| "Файл".into());
    }
    let path = url.path().to_ascii_lowercase();
    let previewable = is_gofile(&url)
        || PREVIEW_EXT
            .iter()
            .any(|extension| path.ends_with(&format!(".{extension}")));
    Some(FileCard {
        name,
        size,
        url: raw.to_owned(),
        previewable,
    })
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let Ok(byte) = u8::from_str_radix(&value[index + 1..index + 3], 16) {
                output.push(byte);
                index += 3;
                continue;
            }
        }
        output.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&output).into_owned()
}

pub fn invite_codes(text: &str) -> Vec<String> {
    let mut codes = Vec::new();
    for token in text.split(|c: char| c.is_whitespace() || c == '<' || c == '>') {
        if !(token.starts_with("http://") || token.starts_with("https://")) {
            continue;
        }
        let Ok(url) = url::Url::parse(token.trim_end_matches(['.', ',', ')'])) else {
            continue;
        };
        if url.path() != "/" {
            continue;
        }
        let Some(code) = url
            .query_pairs()
            .find(|(key, _)| key == "invite")
            .map(|pair| pair.1.into_owned())
        else {
            continue;
        };
        if code.len() >= 8
            && code.len() <= 100
            && code
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            && !codes.contains(&code)
        {
            codes.push(code);
            if codes.len() >= 2 {
                break;
            }
        }
    }
    codes
}

fn invite_only(text: &str) -> bool {
    let raw = text.trim();
    if raw.is_empty() || raw.split_whitespace().count() != 1 {
        return false;
    }
    let Ok(url) = url::Url::parse(&raw) else {
        return false;
    };
    url.path() == "/" && url.query_pairs().any(|(key, _)| key == "invite")
}

#[derive(Clone)]
pub struct ChatMessage {
    pub wire: Message,
    pub body: String,
    pub reply: Option<Reply>,
    pub voice: Option<VoiceMessage>,
    pub file: Option<FileCard>,
    pub invite_codes: Vec<String>,
    pub invite_only: bool,
    pub error: bool,
    pub system: Option<SystemMessage>,
    /// Preformatted message timestamp: avoids chrono formatting on every render.
    pub stamp: String,
}

impl ChatMessage {
    fn new(wire: &Message, online: &Online) -> Self {
        let stamp = format_stamp(wire.created_at);
        // Keep a compact wire copy for rendering; encrypted payload strings and
        // envelopes are discarded immediately after decryption.
        let compact = Message {
            id: wire.id,
            conversation_id: wire.conversation_id,
            sender: wire.sender.clone(),
            display_name: wire.display_name.clone(),
            avatar_emoji: wire.avatar_emoji.clone(),
            payload: belka_protocol::Payload {
                version: 0,
                iv: String::new(),
                ciphertext: String::new(),
                envelopes: Vec::new(),
            },
            created_at: wire.created_at,
            reactions: wire.reactions.clone(),
            role_color: wire.role_color.clone(),
            badge: wire.badge.clone(),
            system: wire.system.clone(),
        };
        if let Some(system) = wire
            .system
            .as_ref()
            .filter(|system| system.kind == "call")
            .cloned()
        {
            return Self {
                wire: compact,
                body: String::new(),
                reply: None,
                voice: None,
                file: None,
                invite_codes: Vec::new(),
                invite_only: false,
                error: false,
                system: Some(system),
                stamp,
            };
        }
        let result = online.session.decrypt(online.pins.as_ref(), wire);
        let error = result.is_err();
        let mut body = result.unwrap_or_else(|e| e.to_string());
        let reply = serde_json::from_str::<ReplyMessage>(&body)
            .ok()
            .map(|message| {
                body = message.text;
                message.belka_reply_v1
            });
        let voice = serde_json::from_str::<VoiceMessage>(&body).ok();
        // The voice marker contains the raw blob key; keep it only in `voice`
        // and never expose it as message text (search, quotes, previews).
        if voice.is_some() {
            use zeroize::Zeroize as _;
            body.zeroize();
            body.clear();
        }
        let file = if voice.is_none() {
            file_card(&body)
        } else {
            None
        };
        let invite_codes = if voice.is_none() && file.is_none() {
            invite_codes(&body)
        } else {
            Vec::new()
        };
        let invite_only = !invite_codes.is_empty() && invite_only(&body);
        Self {
            wire: compact,
            body,
            reply,
            voice,
            file,
            invite_codes,
            invite_only,
            error,
            system: None,
            stamp,
        }
    }
    pub(crate) fn display_text(&self, language: crate::text::Language) -> String {
        if let Some(system) = &self.system {
            let missed = system.status == "missed";
            return language
                .get(match (missed, system.group) {
                    (true, true) => "Missed group call",
                    (true, false) => "Missed call",
                    (false, true) => "Group call ended",
                    (false, false) => "Call ended",
                })
                .to_owned();
        }
        if let Some(voice) = &self.voice {
            let _ = voice;
            return language.get("Voice message").to_owned();
        }
        if let Some(file) = &self.file {
            return format!("📎 {}", file.name);
        }
        if !self.invite_codes.is_empty() {
            return language.get("Server invitation").to_owned();
        }
        self.body.clone()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProfileAnchor {
    Sidebar,
    Chat,
    Roster,
    Voice,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ConsoleTab {
    Overview,
    Members,
    Roles,
    Channels,
}

#[derive(Clone)]
pub enum PromptAction {
    CreateRoom,
    CreateServer,
    Dm,
    JoinInvite,
    RenameServer(i64),
    MakeAdmin { user_id: i64, username: String },
    DeleteUser { user_id: i64, username: String },
    NewChannel { server: i64 },
    CallAdd,
    InviteToVoice,
    DonationProofUrl,
    DonationProofName(String),
    BadgeArtistUrl,
    BadgeArtistNote(String),
    SelfDeletePassword,
    SelfDeleteTotp,
}

pub fn prompt_max_length(action: &PromptAction) -> usize {
    match action {
        PromptAction::CreateRoom => 100,
        PromptAction::CreateServer | PromptAction::RenameServer(_) => 48,
        PromptAction::JoinInvite => 200,
        PromptAction::DonationProofUrl | PromptAction::DonationProofName(_) => 200,
        PromptAction::BadgeArtistUrl | PromptAction::BadgeArtistNote(_) => 200,
        PromptAction::SelfDeletePassword => 128,
        PromptAction::SelfDeleteTotp => 6,
        _ => 32,
    }
}

#[derive(Clone)]
pub struct PromptState {
    pub action: PromptAction,
    pub value: String,
}

/// One effective presence function shared by friends, rosters, profiles and
/// the account dot. `online` is the server's connection truth; the stored raw
/// status is only a preference and must never make an offline user look online.
pub fn effective_presence(online: bool, raw_status: &str) -> &'static str {
    if !online {
        return "offline";
    }
    match raw_status {
        "dnd" => "dnd",
        "invisible" => "offline",
        _ => "online",
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Chat,
    Settings,
    Instances,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CallPhase {
    Incoming,
    Outgoing,
    Active,
}

pub struct Call {
    pub room: i64,
    pub label: String,
    pub phase: CallPhase,
    pub invite: Option<CallEvent>,
    pub direct: bool,
    pub group: bool,
    pub ready: bool,
    pub roster: Vec<belka_protocol::VoiceUser>,
    pub speaking: HashSet<i64>,
    pub video: BTreeMap<(i64, u8), (Instant, iced::widget::image::Handle)>,
    pub zoom: HashSet<(i64, u8)>,
    pub hover_tile: Option<(i64, u8)>,
    pub screen_focus: Option<i64>,
    pub camera_focus: Option<i64>,
    pub show_camera_grid: bool,
    pub panel_hovered: bool,
    pub panel_focus: bool,
    pub screen_monitor: u32,
    pub playback: belka_media::Playback,
    rtc_users: Vec<i64>,
    rtc_pending_signals: Vec<VoiceSignal>,
    media_state_sent: HashMap<i64, (bool, bool)>,
    screen_watch_sent: HashSet<i64>,
    pub admin_muted: bool,
    pub camera_index: u32,
    pub captures: HashMap<video::Source, (u64, video::CaptureHandle)>,
    pub resume_sources: HashSet<video::Source>,
    video_tx: Option<mpsc::Sender<video::Capture>>,
    recipients: Option<watch::Sender<Vec<i64>>>,
    pub attempts: u8,
    pub media_failed: bool,
    pub pending_captures: HashSet<video::Source>,
    pub remote_media: HashMap<i64, (bool, bool)>,
    pub remote_screen_watch: HashSet<i64>,
    pub screen_status: String,
    pub started: Instant,
    pub rtc_enabled: bool,
    pub rtc_bridge: bool,
    rtc_capture: broadcast::Sender<belka_media::Samples>,
}

#[derive(Clone)]
pub enum Field {
    ServerUrl,
    Username,
    Password,
    Totp,
    Bootstrap,
    Draft,
    Search,
    Nickname,
    Name,
    Invite,
    GroupUser,
    DeletePassword,
    DeleteTotp,
    BadgeUrl,
    BadgeNote,
    CallAdd,
    AudioOutput,
    Bio,
    PatchVersion,
    PatchTitle,
    PatchBody,
    DonationUrl,
    RoleName,
    RoleColor,
    RoleRank,
    ChannelName,
    AdmMessageLimit,
    AdmHistoryLimit,
    AdmTextChannels,
    AdmVoiceChannels,
    AdmVoiceLimit,
    AdmGroupLimit,
    AdmVoiceMsgLimit,
    Microphone,
    Camera,
    ScreenAudio,
}

#[derive(Clone)]
pub enum Action {
    Dm(String),
    AddFriend(String),
    FriendReply(i64, bool),
    RoomReply(i64, bool),
    CreateRoom,
    CreateServer,
    JoinServer,
    JoinCode(String),
    InviteFriend(i64, String),
    SetPresence(&'static str),
    Nickname,
    Reaction(i64, String),
    DeleteMessage(i64),
    InstallUpdate,
    InviteToVoice(String),
    InviteToGroup(i64),
    CreateChannel(i64, &'static str),
    DeleteChannel(i64, i64),
    BlockUser(i64, bool),
    ResetPin(i64),
    DeleteAccount,
    DeleteVoice(i64),
    CreateInvite(i64),
    JoinPublicServer(i64),
    OpenServer(i64),
    RequestBadge(&'static str),
    ReviewBadge(i64, bool),
    RemoveBadge(i64, String, String),
    GrantBadge(i64, String),
    DeleteConversation(i64),
    KickMember(i64, i64, &'static str),
    VoiceMute(i64, i64, bool),
    UpdateBio(String),
    UpdateDmPolicy(String),
    PatchNoteSave(i64, String),
    PatchNoteCreate(String, String, String),
    DonationSave(String),
    OpenLink(String),
    AdminDeleteUser(i64, String),
    SaveRole(i64, Option<i64>),
    DeleteRole(i64, i64),
    AssignRole(i64, i64, Option<i64>),
    RemoveFriend(i64),
    RenameServer(i64, String),
    DeleteServer(i64),
    LeaveServer(i64),
    GrantAdmin(i64, String),
    SaveAdmin(AdminSettings),
    AdminCleanup,
}

#[derive(Clone, Copy)]
pub enum TotpAction {
    Prepare,
    Enable,
    Disable,
}

#[derive(Clone)]
pub enum Ui {
    Field(Field, String),
    Authenticate(bool),
    Authenticated(u64, Result<Arc<Online>, AuthFailure>),
    Logout,
    Panel(Panel),
    Network(Network),
    Instance(Network, String),
    AddServer(Network),
    SwitchNetwork,
    ConfirmSwitchNetwork(Network),
    CancelConnection,
    RetryConnection,
    ConnectionProgress(u64, &'static str),
    ConnectionFallback(u64, Network, String),
    Prepared(u64, Settings, Result<Prepared, &'static str>),
    Restored(u64, Option<Arc<Online>>),
    SignedOut(u64),
    Watchdog(u64, u64, bool),
    Recovered(u64, u64, Option<Prepared>),
    Discover,
    Discovered(u64, Network, String, Arc<Discovery>),
    Theme(u8),
    Square(bool),
    Mute(bool),
    NotificationSound(bool),
    Autoplay(bool),
    Language(&'static str),
    Select(i64, String),
    Home,
    Server(i64),
    Channels(u64, i64, Result<Vec<Channel>, String>),
    Latest(u64, u64, Result<Vec<Conversation>, String>),
    Lists(u64, Arc<Lists>),
    GetConfig,
    Configure(u64, Option<RtcConfig>),
    Loaded(u64, u64, i64, bool, Result<(Vec<ChatMessage>, i64, bool), String>),
    Members(u64, i64, Result<Vec<Member>, String>),
    More,
    Send,
    SentDraft(u64, i64, String, Option<Reply>, Result<(), String>),
    MuteTime(u64, u64),
    Read(u64),
    Ws(u64, u64, Arc<Update>),
    Alternate(u64, u64, Option<Prepared>),
    Run(Action),
    Finished(u64, Result<Option<(i64, String)>, String>),
    Search,
    SearchTimer(u64),
    Found(u64, String, Result<Vec<Profile>, String>),
    Roster,
    Profile(i64, ProfileAnchor),
    ProfileLoaded(u64, i64, Result<Profile, String>),
    Close,
    Focus(bool),
    Reply(Reply),
    Unreply,
    Jump(i64),
    Attach,
    Upload,
    FilePicked(u64, Option<PathBuf>),
    Uploaded(u64, i64, Result<Option<String>, String>),
    Link(String),
    PlayVoice(i64),
    RecordVoice,
    StartRecording,
    FinishRecording(bool),
    VoiceSent(u64, u64, i64, Result<bool, String>),
    VoiceClip(u64, u64, i64, Result<Vec<u8>, String>),
    VoicePlayed(u64, u64, i64, bool),
    CheckUpdate,
    Checked(u64, Result<UpdateCheck, String>),
    TotpSettings,
    GroupInvite(i64),
    ConfigureTotp(TotpAction),
    TotpConfigured(u64, Result<Option<Zeroizing<String>>, String>),
    Confirm(Action),
    Keys,
    GetKeys(u64, i64, Result<(Vec<(String, String)>, Vec<Peer>), String>),
    StartCall(i64, String, bool),
    JoinAvailableCall(i64, String, bool),
    Answer(bool),
    InviteAnswered(u64, i64, Option<i64>, String, Result<(), String>),
    ReturnToCall,
    InviteDeclined(u64, Result<(), String>),
    Hangup,
    Mic,
    Deafen,
    CallAdd,
    InviteCallFriend(String),
    SwitchCamera,
    ToggleScreenAudio,
    Hover(Option<(i64, u8)>),
    CallPanelHover(bool),
    ScreenFocus(Option<i64>),
    ZoomCamera(i64),
    StageCloseScreen,
    StageCloseCamera,
    CaptureMonitor(u32),
    MixMute(i64),
    MixVolume(i64, f32),
    BlockDm(i64),
    BlockDmLoaded(u64, i64, Result<Profile, String>),
    Zoom((i64, u8)),
    Capture(video::Source),
    CaptureReady(
        u64,
        u64,
        video::Source,
        Result<
            (
                Arc<Mutex<Option<video::CaptureHandle>>>,
                Arc<Mutex<Option<oneshot::Receiver<video::Source>>>>,
            ),
            String,
        >,
    ),
    CaptureEnded(u64, video::Source),
    MonitorsLoaded(u64, Vec<(u32, String)>),
    ExpireVideo,
    Relay(u64, u64, Notice),
    Rejoin(u64, u64),
    Tick,
    WatchdogTick,
    RetryMedia,
    MessagesScrolled(f32),
    WindowId(Option<window::Id>),
    WindowDrag,
    WindowMinimize,
    WindowMaximize,
    WindowClose,
    OpenDialog(Dialog),
    DeleteAccount,
    PatchNotes,
    PatchNotesLoaded(u64, Result<Vec<belka_protocol::PatchNote>, String>),
    PublicServers,
    PublicServersLoaded(u64, Result<Vec<belka_protocol::PublicServer>, String>),
    Donation,
    DonationLoaded(u64, Result<belka_protocol::DonationInfo, String>),
    BadgeRequests,
    BadgeRequestsLoaded(u64, Result<Vec<Value>, String>),
    InviteCreated(u64, i64, Result<belka_protocol::InvitePreview, String>),
    PreviewLoaded(String, Result<belka_protocol::InvitePreview, String>),
    ReactionsLoaded(u64, i64, i64, Result<Vec<belka_protocol::Reaction>, String>),
    Roles(u64, i64, Result<Vec<belka_protocol::ServerRole>, String>),
    WorkshopInfoLoaded(u64, Result<belka_protocol::AndroidUpdateInfo, String>),
    Copy(String),
    OpenPrivacy(&'static str),
    PromptInput(String),
    PromptSubmit,
    ConfirmRun(Action),
    CopyMessage(i64),
    ReplyFromMessage(i64),
    RolePerm(&'static str),
    OpenRoleEditor(Option<i64>),
    SaveRole,
    SaveAdmin,
    AdminLoaded(u64, Result<AdminSettings, String>),
    AdminSaved(u64, Result<(), String>),
    ConsoleMembers(u64, i64, Result<Vec<Member>, String>),
    StatsLoaded(Result<PublicStats, String>),
    SaveDonation(String),
    AllowNotifications,
    NotificationsChecked(bool),
    DmPolicyChoice(String),
    TotpStatus(String),
    PatchEditOpen(i64),
    PatchEditInput(String),
    BioEditorAction(iced::widget::text_editor::Action),
    PatchBodyAction(iced::widget::text_editor::Action),
    PatchEditAction(iced::widget::text_editor::Action),
    PatchEditSave,
    PatchEditCancel,
    InvitePreviewForJoin(u64, String, Result<belka_protocol::InvitePreview, String>),
    CameraDevices(u64, Vec<(String, String)>),
    Resized(f32, f32),
    OpenProfileLink(String),
    NoiseSuppression(bool),
    PushToTalk(bool),
    Ptt(bool),
    AdminWeekly(bool),
    AdminAutoUpdate(bool),
    AdminWebrtc(bool),
    ConsoleTab(ConsoleTab),
    AdminUpdateBanner(u64, Result<UpdateCheck, String>),
    DismissAdminUpdate,
    ChannelKind(&'static str),
    ChannelContext {
        server: i64,
        channel: i64,
        name: String,
        voice: bool,
        can_delete: bool,
    },
    InviteFriendChoice(String),
    RoleColorCycle,
    RoleColorPick,
    MixVolumeAbs(i64, f32),
    Noop,
}

impl std::fmt::Debug for Ui {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Ui").finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub enum AuthFailure {
    Totp(Zeroizing<String>),
    Bootstrap(String),
    Other(String),
}

#[derive(Default, Clone)]
pub struct Lists {
    pub profile: Option<Profile>,
    pub friends: Vec<Friend>,
    pub requests: Vec<Invitation>,
    pub rooms: Vec<Invitation>,
    pub servers: Vec<Server>,
    pub calls: Vec<CallEvent>,
    pub active_calls: Vec<Value>,
}

#[derive(Clone)]
pub enum Dialog {
    SwitchNetwork(Network),
    AddServer,
    Attach,
    RecordVoice,
    InviteGroup(i64),
    Totp {
        enabled: bool,
        secret: Option<Zeroizing<String>>,
    },
    Confirm(Action),
    Keys,
    DeleteAccount,
    PatchNotes,
    PublicServers,
    Donation,
    ConfigurePayment,
    BadgeRequest(&'static str),
    BadgeRequests,
    InviteLink(String),
    CallInvitePicker,
    JoinInvite {
        code: String,
        preview: belka_protocol::InvitePreview,
    },
    DeleteChannelConfirm {
        server: i64,
        channel: i64,
        name: String,
        voice: bool,
        console: bool,
    },
    DeleteConversationConfirm {
        conversation: i64,
        label: String,
        group: bool,
    },
    DeleteServerConfirm {
        server: i64,
        name: String,
        public: bool,
    },
    LeaveServer {
        server: i64,
        name: String,
    },
    DeleteRoleConfirm {
        server: i64,
        role: i64,
        name: String,
    },
    MemberModerationConfirm {
        server: i64,
        user_id: i64,
        username: String,
        action: &'static str,
        label: &'static str,
    },
    InviteFriend {
        server: i64,
    },
    ScreenPicker,
    Workshop,
    Prompt(PromptState),
    MessageActions(i64),
    ReactionPicker(i64),
    ParticipantMenu(i64),
    MediaSettings,
    ServerConsole(ConsoleTab),
    RoleEditor(Option<i64>),
}

static NOTIFICATION_CLICKS: std::sync::Mutex<Vec<i64>> = std::sync::Mutex::new(Vec::new());
// Latest pointer position, updated without publishing a Ui message. Tracking
// mouse movement through the runtime event stream used to schedule a full
// update/view rebuild for every cursor pixel.
static CURSOR_POS: Mutex<(f32, f32)> = Mutex::new((360.0, 160.0));

fn cursor_position() -> (f32, f32) {
    CURSOR_POS
        .lock()
        .map(|guard| *guard)
        .unwrap_or((360.0, 160.0))
}

fn runtime_event(event: iced::Event, handled: event::Status, _window: window::Id) -> Option<Ui> {
    match event {
        iced::Event::Window(window::Event::CloseRequested) => Some(Ui::WindowClose),
        iced::Event::Window(window::Event::Focused) => Some(Ui::Focus(true)),
        iced::Event::Window(window::Event::Unfocused) => Some(Ui::Focus(false)),
        iced::Event::Window(window::Event::Resized(size)) => {
            Some(Ui::Resized(size.width, size.height))
        }
        iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
            if let Ok(mut cursor) = CURSOR_POS.lock() {
                *cursor = (position.x, position.y);
            }
            None
        }
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Escape),
            ..
        }) if handled == event::Status::Ignored => Some(Ui::Close),
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Space),
            ..
        }) if handled == event::Status::Ignored => Some(Ui::Ptt(true)),
        iced::Event::Keyboard(keyboard::Event::KeyReleased {
            key: keyboard::Key::Named(keyboard::key::Named::Space),
            ..
        }) => Some(Ui::Ptt(false)),
        _ => None,
    }
}

pub struct App {
    pub settings: Settings,
    pub language: Language,
    pub panel: Panel,
    pub username: String,
    pub password: Zeroizing<String>,
    pub totp: Zeroizing<String>,
    pub needs_totp: bool,
    pub bootstrap_code: Zeroizing<String>,
    pub needs_bootstrap: bool,
    pub totp_busy: bool,
    pub busy: bool,
    pub status: String,
    pub status_error: bool,
    pub toasts: Vec<(String, std::time::Instant, bool)>,
    pub settings_status: String,
    pub settings_status_at: Option<Instant>,
    pub pending_profile_save: bool,
    pub pending_admin_action: bool,
    pub connected: bool,
    pub online: Option<Arc<Online>>,
    pub instances: Vec<(Network, Instance)>,
    pub startup: Startup,
    pub picker: Option<Settings>,
    pub target: Option<Settings>,
    pub server_url: String,
    pub discovering: bool,
    pub conversations: Vec<Conversation>,
    pub conversation_activity: HashMap<i64, i64>,
    pub search_generation: u64,
    pub search_loading: bool,
    pub found_query: String,
    pub refresh_search_on_finish: bool,
    pub lists: Arc<Lists>,
    pub channels: Vec<Channel>,
    pub server: Option<i64>,
    pub active: Option<(i64, String)>,
    pub messages: Vec<ChatMessage>,
    pub members: Vec<Member>,
    pub presence: HashMap<i64, Presence>,
    pub show_roster: bool,
    pub show_profile: Option<Profile>,
    pub profile_anchor: ProfileAnchor,
    pub profile_anchor_pos: (f32, f32),
    pub call_notice: Option<(String, Instant)>,
    pub draft: String,
    drafts: HashMap<i64, (String, Option<Reply>)>,
    message_retries: HashMap<i64, (String, String, Instant)>,
    pub reply: Option<Reply>,
    pub highlight: Option<i64>,
    pub highlight_since: Option<Instant>,
    pub search: String,
    pub found: Vec<Profile>,
    pub nickname: String,
    pub name: String,
    pub invite: String,
    pub invite_friend_username: String,
    pub group_user: String,
    pub dialogs: Vec<Dialog>,
    pub message_limit: usize,
    pub rtc_config: RtcConfig,
    pub mute_until: Option<Instant>,
    pub playing: Option<i64>,
    pub voice_loading: Option<i64>,
    pub voice_played: HashSet<i64>,
    pub voice_errors: HashMap<i64, String>,
    pub recording_since: Option<Instant>,
    pub check: Option<UpdateCheck>,
    pub call: Option<Call>,
    pub controls: Arc<Controls>,
    pub available_calls: HashMap<i64, bool>,
    pub available_call_members: HashMap<i64, Vec<belka_protocol::VoiceUser>>,
    pub invite_previews: HashMap<String, belka_protocol::InvitePreview>,
    pub patch_notes: Vec<belka_protocol::PatchNote>,
    pub public_servers: Vec<belka_protocol::PublicServer>,
    pub badge_requests: Vec<Value>,
    pub donation: Option<belka_protocol::DonationInfo>,
    pub badge_url: String,
    pub badge_note: String,
    pub delete_password: Zeroizing<String>,
    pub delete_totp: Zeroizing<String>,
    pub watch: Option<Value>,
    pub audio_outputs: Vec<String>,
    pub bio: String,
    pub bio_editor: iced::widget::text_editor::Content,
    pub patch_editor: iced::widget::text_editor::Content,
    pub patch_edit_editor: iced::widget::text_editor::Content,
    pub dm_policy: String,
    pub patch_version: String,
    pub patch_title: String,
    pub patch_body: String,
    pub donation_url: String,
    pub android_update: Option<belka_protocol::AndroidUpdateInfo>,
    pub roles: Vec<belka_protocol::ServerRole>,
    pub role_name: String,
    pub role_color: String,
    pub role_rank: String,
    pub role_permissions: ServerPermissions,
    pub role_edit_id: Option<i64>,
    pub channel_name: String,
    pub channel_kind: String,
    pub console_members: Vec<Member>,
    pub console_loaded: Option<i64>,
    pub admin_loaded: bool,
    pub adm_message_limit: String,
    pub adm_history_limit: String,
    pub adm_text_channels: String,
    pub adm_voice_channels: String,
    pub adm_voice_limit: String,
    pub adm_group_limit: String,
    pub adm_voice_msg_limit: String,
    pub adm_weekly: bool,
    pub adm_auto_update: bool,
    pub adm_webrtc: bool,
    pub admin_status: String,
    pub audio_inputs: Vec<String>,
    pub stats: Option<PublicStats>,
    pub key_peers: Vec<Peer>,
    pub key_rows: Vec<(String, String)>,
    pub camera_devices: Vec<(String, String)>,
    pub patch_edit_id: Option<i64>,
    pub patch_edit_body: String,
    pub patch_loading: bool,
    pub patch_error: String,
    pub public_loading: bool,
    pub public_error: String,
    pub badge_loading: bool,
    pub badge_error: String,
    pub donation_loading: bool,
    pub donation_error: String,
    pub console_loading: bool,
    pub console_error: String,
    pub console_status: String,
    pub pending_channel_create: bool,
    pending_member_role: Option<i64>,
    pending_moderation: Option<i64>,
    pub patch_notes_loaded: bool,
    pub admin_update_notice: Option<(Vec<String>, Instant)>,
    pub admin_update_checked: bool,
    pub admin_update_pending: bool,
    pub pending_join_server: bool,
    pub pending_leave_server: Option<i64>,
    pub pending_auto_open_channel: bool,
    pub pending_presence: Option<(&'static str, String)>,
    pub presence_previous: Option<String>,
    pub pending_profile_delete: Option<i64>,
    pub profile_action_pending: bool,
    pub badge_review_pending: Option<i64>,
    pub dm_policy_dirty: bool,
    pub bio_dirty: bool,
    pub totp_status: String,
    pub totp_was_disable: bool,
    pub window_width: f32,
    pub window_height: f32,
    pub messages_scrolled_armed: bool,
    pub window_id: Option<window::Id>,
    pub window_maximized: bool,
    pub join_preview_pending: bool,
    pub message_status: String,
    pub media_status: String,
    pub screen_monitors: Vec<(u32, String)>,
    pub uploading: bool,
    pub pending_upload_path: Option<PathBuf>,
    pub history_reset_at: Option<Instant>,
    pub older_available: bool,
    pub history_floor: i64,
    pub weekly_history: bool,
    pub anim: f32,
    pub upload_progress: f32,
    blocked_peers: HashSet<i64>,
    store: Option<Arc<Store>>,
    prepared: Option<Prepared>,
    connection_task: Option<iced::task::Handle>,
    recovery_task: Option<iced::task::Handle>,
    discovery_generation: u64,
    open_picker_after_prepare: bool,
    watchdog_due: Instant,
    watchdog_failures: u8,
    watchdog_pending: bool,
    generation: u64,
    socket_generation: u64,
    alternate_pending: bool,
    alternate_task: Option<iced::task::Handle>,
    control_task: Option<tokio::task::JoinHandle<()>>,
    last_alternate: Option<Instant>,
    revision: u64,
    list_revision: u64,
    media_generation: u64,
    capture_generation: u64,
    pub loading: bool,
    sending: bool,
    account_deleting: bool,
    cleanup_pending: bool,
    reaction_pending: Option<i64>,
    pending_success: Option<&'static str>,
    window_focused: bool,
    last_notice: Option<Instant>,
    last_send: Option<Instant>,
    last_read_mark: Option<Instant>,
    swap_guard: Option<Instant>,
    status_seen: String,
    status_at: Instant,
    pub profile_requested: Option<i64>,
    ctl: Option<mpsc::UnboundedSender<Command>>,
    stop_media: Option<oneshot::Sender<()>>,
    stop_sound: Option<oneshot::Sender<()>>,
    stop_recording: Option<oneshot::Sender<bool>>,
    recording_sequence: u64,
    playback_sequence: u64,
    stop_ring: Option<oneshot::Sender<()>>,
    rtc: Option<mpsc::UnboundedSender<belka_webrtc::Input>>,
    rtc_audio: Option<tokio::task::JoinHandle<()>>,
}

fn message_scroll() -> scrollable::Id {
    scrollable::Id::new("messages")
}

async fn resume_saved(
    api: &Api,
    network: Network,
    username: &str,
    password: &Zeroizing<String>,
) -> Option<(Api, Arc<Session>)> {
    let (origin, user) = (api.origin().to_owned(), username.to_owned());
    let mut saved =
        tokio::task::spawn_blocking(move || store::stored_session(network, &origin, &user))
            .await
            .ok()??;
    let restored = api
        .clone()
        .resume(&saved, username, password.clone())
        .await
        .ok()?;
    if saved.enable_device_restore(&restored.1).is_ok() {
        let origin = api.origin().to_owned();
        let _ = tokio::task::spawn_blocking(move || {
            store::store_device_session(network, &origin, &saved)
        })
        .await;
    }
    Some(restored)
}

async fn forget_saved(network: Network, online: Arc<Online>) {
    let _ = tokio::task::spawn_blocking(move || {
        store::forget_device_session(network, online.api.origin(), Some(&online.api));
        if online.saved {
            store::forget_session(
                network,
                online.api.origin(),
                &online.session.username,
                Some(&online.api),
            );
        }
    })
    .await;
}

fn receiver_stream<T: Send + 'static>(
    rx: mpsc::Receiver<T>,
) -> impl futures_util::Stream<Item = T> {
    futures_util::stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|item| (item, rx))
    })
}

fn error(error: impl std::fmt::Display) -> String {
    error.to_string()
}

pub fn external_link(text: &str) -> bool {
    url::Url::parse(text).is_ok_and(|url| {
        matches!(url.scheme(), "https" | "http")
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none()
    })
}

pub fn invite_code_from_input(value: &str) -> String {
    match url::Url::parse(value) {
        Ok(url) => url
            .query_pairs()
            .find(|(key, _)| key == "invite")
            .map(|(_, value)| value.into_owned())
            .unwrap_or_default(),
        Err(_) => value
            .trim()
            .trim_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_owned(),
    }
}

async fn join_invite(api: &Api, code: &str) -> Result<Option<(i64, String)>, belka_api::Error> {
    let server: belka_protocol::Server = api
        .post(&format!("/invites/{code}/join"), &json!({}))
        .await?
        .json()
        .await?;
    Ok(Some((server.id, server.name)))
}

impl App {
    pub fn new() -> (Self, Task<Ui>) {
        Self::with_store(Store::open().ok().map(Arc::new))
    }

    #[cfg(test)]
    pub(crate) fn for_view_test() -> Self {
        Self::with_store(None).0
    }

    fn with_store(store: Option<Arc<Store>>) -> (Self, Task<Ui>) {
        let mut settings = store
            .as_ref()
            .and_then(|s| s.settings())
            .unwrap_or_default();
        let returning = settings.network_chosen
            || settings.endpoint.trim_end_matches('/') != belka_protocol::CLEARNET;
        if returning {
            if let Some(endpoint) = settings.last_good(settings.network) {
                settings.endpoint = endpoint.to_owned();
            }
        }
        settings.remember = true;
        let language = Language::from_code(&settings.language);
        let mut app = Self {
            settings,
            language,
            panel: Panel::Chat,
            username: String::new(),
            password: Zeroizing::default(),
            totp: Zeroizing::default(),
            needs_totp: false,
            bootstrap_code: Zeroizing::default(),
            needs_bootstrap: false,
            totp_busy: false,
            busy: false,
            status: String::new(),
            status_error: false,
            toasts: Vec::new(),
            settings_status: String::new(),
            settings_status_at: None,
            pending_profile_save: false,
            pending_admin_action: false,
            connected: false,
            online: None,
            instances: vec![],
            startup: Startup::Choose,
            picker: None,
            target: None,
            server_url: String::new(),
            discovering: false,
            conversations: vec![],
            conversation_activity: HashMap::new(),
            search_generation: 0,
            search_loading: false,
            found_query: String::new(),
            refresh_search_on_finish: false,
            lists: Arc::default(),
            channels: vec![],
            server: None,
            active: None,
            messages: vec![],
            members: vec![],
            presence: HashMap::new(),
            show_roster: false,
            show_profile: None,
            profile_anchor: ProfileAnchor::Sidebar,
            profile_anchor_pos: (360.0, 160.0),
            call_notice: None,
            draft: String::new(),
            drafts: HashMap::new(),
            message_retries: HashMap::new(),
            reply: None,
            highlight: None,
            highlight_since: None,
            search: String::new(),
            found: vec![],
            nickname: String::new(),
            name: String::new(),
            invite: String::new(),
            invite_friend_username: String::new(),
            group_user: String::new(),
            dialogs: Vec::new(),
            message_limit: 500,
            rtc_config: RtcConfig::default(),
            playing: None,
            voice_loading: None,
            voice_played: HashSet::new(),
            voice_errors: HashMap::new(),
            recording_since: None,
            check: None,
            call: None,
            controls: Arc::default(),
            available_calls: HashMap::new(),
            available_call_members: HashMap::new(),
            invite_previews: HashMap::new(),
            patch_notes: Vec::new(),
            public_servers: Vec::new(),
            badge_requests: Vec::new(),
            donation: None,
            badge_url: String::new(),
            badge_note: String::new(),
            delete_password: Zeroizing::default(),
            delete_totp: Zeroizing::default(),
            watch: None,
            audio_outputs: Vec::new(),
            bio: String::new(),
            bio_editor: iced::widget::text_editor::Content::new(),
            patch_editor: iced::widget::text_editor::Content::new(),
            patch_edit_editor: iced::widget::text_editor::Content::new(),
            dm_policy: "all".into(),
            patch_version: String::new(),
            patch_title: String::new(),
            patch_body: String::new(),
            donation_url: String::new(),
            android_update: None,
            roles: Vec::new(),
            role_name: String::new(),
            role_color: String::new(),
            role_rank: String::new(),
            role_permissions: ServerPermissions::default(),
            role_edit_id: None,
            channel_name: String::new(),
            channel_kind: "text".into(),
            console_members: Vec::new(),
            console_loaded: None,
            admin_loaded: false,
            adm_message_limit: "500".into(),
            adm_history_limit: "100000".into(),
            adm_text_channels: "4".into(),
            adm_voice_channels: "2".into(),
            adm_voice_limit: "8".into(),
            adm_group_limit: "8".into(),
            adm_voice_msg_limit: "10".into(),
            adm_weekly: false,
            adm_auto_update: true,
            adm_webrtc: false,
            admin_status: String::new(),
            audio_inputs: Vec::new(),
            stats: None,
            key_peers: Vec::new(),
            key_rows: Vec::new(),
            camera_devices: Vec::new(),
            patch_edit_id: None,
            patch_edit_body: String::new(),
            patch_loading: false,
            patch_error: String::new(),
            public_loading: false,
            public_error: String::new(),
            badge_loading: false,
            badge_error: String::new(),
            donation_loading: false,
            donation_error: String::new(),
            console_loading: false,
            console_error: String::new(),
            console_status: String::new(),
            pending_channel_create: false,
            pending_member_role: None,
            pending_moderation: None,
            patch_notes_loaded: false,
            admin_update_notice: None,
            admin_update_checked: false,
            admin_update_pending: false,
            pending_join_server: false,
            pending_leave_server: None,
            pending_auto_open_channel: false,
            pending_presence: None,
            presence_previous: None,
            pending_profile_delete: None,
            profile_action_pending: false,
            badge_review_pending: None,
            dm_policy_dirty: false,
            bio_dirty: false,
            totp_status: String::new(),
            totp_was_disable: false,
            window_width: 1280.0,
            window_height: 800.0,
            messages_scrolled_armed: false,
            window_id: None,
            window_maximized: false,
            join_preview_pending: false,
            message_status: String::new(),
            media_status: String::new(),
            screen_monitors: Vec::new(),
            uploading: false,
            pending_upload_path: None,
            history_reset_at: None,
            older_available: false,
            history_floor: 0,
            weekly_history: false,
            anim: 0.0,
            upload_progress: 0.0,
            blocked_peers: HashSet::new(),
            mute_until: None,
            store,
            prepared: None,
            connection_task: None,
            recovery_task: None,
            discovery_generation: 0,
            open_picker_after_prepare: false,
            watchdog_due: Instant::now(),
            watchdog_failures: 0,
            watchdog_pending: false,
            generation: 0,
            socket_generation: 0,
            alternate_pending: false,
            alternate_task: None,
            control_task: None,
            last_alternate: None,
            revision: 0,
            list_revision: 0,
            media_generation: 0,
            capture_generation: 0,
            loading: false,
            sending: false,
            account_deleting: false,
            cleanup_pending: false,
            reaction_pending: None,
            pending_success: None,
            window_focused: true,
            last_notice: None,
            last_send: None,
            last_read_mark: None,
            swap_guard: None,
            status_seen: String::new(),
            status_at: Instant::now(),
            profile_requested: None,
            ctl: None,
            stop_media: None,
            stop_sound: None,
            stop_recording: None,
            recording_sequence: 0,
            playback_sequence: 0,
            stop_ring: None,
            rtc: None,
            rtc_audio: None,
        };
        let initial_origin = Api::parse_origin(&app.settings.endpoint, app.settings.network).ok();
        app.instances = connection::instances(
            app.store.as_deref(),
            app.settings.network,
            initial_origin
                .as_ref()
                .map_or(&app.settings.endpoint, url::Url::as_str),
            &[],
        );
        let startup = if returning {
            app.prepare(app.settings.clone(), true)
        } else {
            Task::none()
        };
        (app, startup)
    }

    pub fn mine(&self) -> Option<i64> {
        self.online.as_ref().map(|online| online.session.id)
    }

    pub fn subscription(&self) -> Subscription<Ui> {
        let events = event::listen_with(runtime_event);
        // Only run the animation/timer clock while something visible actually
        // changes. An idle connected window previously repainted the whole
        // view four times a second forever.
        let needs_tick = self.loading
            || self.uploading
            || self.recording_since.is_some()
            || self.call_notice.is_some()
            || !self.status.is_empty()
            || !self.toasts.is_empty()
            || self.settings_status_at.is_some()
            || self.highlight_since.is_some()
            || self.history_reset_at.is_some()
            || self.admin_update_notice.is_some()
            || self.call.as_ref().is_some_and(|call| {
                matches!(call.phase, CallPhase::Incoming | CallPhase::Outgoing)
                    || call.media_failed
                    || call.roster.iter().any(|member| member.reconnecting)
            });
        let mut subscriptions = vec![events];
        if needs_tick {
            subscriptions.push(iced::time::every(Duration::from_millis(100)).map(|_| Ui::Tick));
        } else if !self.window_focused {
            // Background click queue for notifications while unfocused.
            subscriptions.push(iced::time::every(Duration::from_secs(1)).map(|_| Ui::Tick));
        }
        if self.online.is_some()
            && self
                .prepared
                .as_ref()
                .is_some_and(|prepared| prepared.node.is_some())
            && !self.switch_blocked()
        {
            subscriptions
                .push(iced::time::every(Duration::from_secs(10)).map(|_| Ui::WatchdogTick));
        }
        if self
            .call
            .as_ref()
            .is_some_and(|call| call.phase == CallPhase::Active)
        {
            subscriptions.push(iced::time::every(Duration::from_secs(15)).map(|_| Ui::GetConfig));
            subscriptions.push(iced::time::every(Duration::from_secs(1)).map(|_| Ui::ExpireVideo));
        }
        Subscription::batch(subscriptions)
    }

    pub fn update(&mut self, message: Ui) -> Task<Ui> {
        match message {
            Ui::Field(field, value) => match field {
                Field::ServerUrl => self.server_url = value,
                Field::Username => self.username = value,
                Field::Password => self.password = Zeroizing::new(value),
                Field::Draft => self.draft = value,
                Field::Search => {
                    self.search = value;
                    let query = self.search.trim().to_owned();
                    self.search_generation = self.search_generation.wrapping_add(1);
                    if query.is_empty() {
                        self.found.clear();
                        self.found_query.clear();
                        self.search_loading = false;
                        return Task::none();
                    }
                    self.found.clear();
                    self.found_query.clear();
                    self.search_loading = true;
                    let generation = self.search_generation;
                    return Task::perform(
                        tokio::time::sleep(Duration::from_millis(300)),
                        move |_| Ui::SearchTimer(generation),
                    );
                }
                Field::Name => self.name = value.chars().take(48).collect(),
                Field::Invite => self.invite = value,
                Field::GroupUser => self.group_user = value,
                Field::DeletePassword => self.delete_password = Zeroizing::new(value),
                Field::DeleteTotp => self.delete_totp = Zeroizing::new(value),
                Field::BadgeUrl => self.badge_url = value,
                Field::BadgeNote => self.badge_note = value,
                Field::CallAdd => self.group_user = value,
                Field::AudioOutput => {
                    self.controls.set_output_device(value.clone());
                    self.settings.output_device = value;
                    self.save();
                }
                Field::Microphone => {
                    self.controls.set_microphone_device(value.clone());
                    self.settings.microphone = value;
                    self.save();
                }
                Field::ScreenAudio => {
                    self.settings.screen_audio = value.clone();
                    self.controls.set_screen_audio_device(value);
                    self.save();
                    self.media_status = self
                        .language
                        .get("Source will be used on next screen share.")
                        .to_owned();
                }
                Field::Camera => {
                    self.settings.camera = value;
                    self.save();
                    let index = self.settings.camera.parse::<u32>().unwrap_or(u32::MAX);
                    if let Some(call) = &mut self.call {
                        call.camera_index = index;
                    }
                    let active = self
                        .call
                        .as_ref()
                        .is_some_and(|call| call.captures.contains_key(&video::Source::Camera));
                    if active {
                        return self.replace_capture(video::Source::Camera);
                    }
                }
                Field::Bio => {
                    self.bio = value.chars().take(100).collect();
                    self.bio_dirty = true;
                }
                Field::PatchVersion => self.patch_version = value.chars().take(32).collect(),
                Field::PatchTitle => self.patch_title = value.chars().take(160).collect(),
                Field::PatchBody => self.patch_body = value,
                Field::Totp => {
                    self.totp = Zeroizing::new(
                        value
                            .chars()
                            .filter(|c| c.is_ascii_digit())
                            .take(6)
                            .collect::<String>(),
                    )
                }
                Field::Bootstrap => {
                    self.bootstrap_code = Zeroizing::new(value.chars().take(128).collect())
                }
                Field::Nickname => self.nickname = value.chars().take(32).collect(),
                Field::RoleColor => {
                    let value: String = value.chars().take(7).collect();
                    self.role_color = value;
                }
                Field::RoleRank => {
                    self.role_rank = value.chars().take(6).collect();
                }
                Field::DonationUrl => self.donation_url = value.chars().take(1000).collect(),
                Field::RoleName => self.role_name = value.chars().take(32).collect(),
                Field::ChannelName => self.channel_name = value.chars().take(32).collect(),
                Field::AdmMessageLimit => self.adm_message_limit = value,
                Field::AdmHistoryLimit => self.adm_history_limit = value,
                Field::AdmTextChannels => self.adm_text_channels = value,
                Field::AdmVoiceChannels => self.adm_voice_channels = value,
                Field::AdmVoiceLimit => self.adm_voice_limit = value,
                Field::AdmGroupLimit => self.adm_group_limit = value,
                Field::AdmVoiceMsgLimit => self.adm_voice_msg_limit = value,
            },
            Ui::Authenticate(register) => return self.authenticate(register),
            Ui::Authenticated(gen, result) if gen == self.generation => {
                return self.authenticated(result)
            }
            Ui::Logout => {
                if let Some(call) = &self.call {
                    let conversation_id = call.room;
                    let command = match call.phase {
                        CallPhase::Outgoing => Command::CallCancel { conversation_id },
                        CallPhase::Incoming => Command::CallDecline { conversation_id },
                        CallPhase::Active if call.direct => Command::CallEnd { conversation_id },
                        CallPhase::Active => Command::VoiceLeave { conversation_id },
                    };
                    self.command(command);
                }
                let old = self.online.clone();
                let network = self.settings.network;
                self.disallow_restoration();
                self.reset();
                self.busy = false;
                self.panel = Panel::Chat;
                if let Some(online) = old {
                    let gen = self.generation;
                    return Task::perform(
                        async move {
                            let _ = tokio::time::timeout(
                                Duration::from_secs(4),
                                post_empty(&online.api, "/logout"),
                            )
                            .await;
                            forget_saved(network, online).await;
                        },
                        move |_| Ui::SignedOut(gen),
                    );
                }
            }
            Ui::SignedOut(gen) if gen == self.generation => self.busy = false,
            Ui::Panel(panel) => {
                self.status.clear();
                if panel == Panel::Instances {
                    return self.open_picker();
                }
                self.picker = None;
                let opening_settings = panel == Panel::Settings && self.panel != Panel::Settings;
                self.panel = panel;
                if panel == Panel::Settings {
                    self.audio_outputs = belka_media::output_devices();
                    self.audio_inputs = belka_media::input_devices();
                    if opening_settings {
                        self.bio_dirty = false;
                        self.dm_policy_dirty = false;
                        self.admin_status.clear();
                        if let Some(profile) = self.lists.profile.as_ref() {
                            self.bio = profile.bio.clone();
                            self.bio_editor =
                                iced::widget::text_editor::Content::with_text(&self.bio);
                            self.dm_policy = profile.dm_policy.clone();
                            self.nickname = profile.display_name.clone();
                        }
                        let logged_in = self.online.is_some();
                        if logged_in {
                            let admin = self.lists.profile.as_ref().is_some_and(|p| p.is_admin);
                            let mut tasks = vec![self.directory()];
                            if admin {
                                self.admin_loaded = false;
                                tasks.push(self.load_admin_settings());
                            }
                            tasks.push(self.load_donation());
                            return Task::batch(tasks);
                        }
                    }
                }
            }
            Ui::Network(network)
                if matches!(self.startup, Startup::Choose) && self.online.is_none() =>
            {
                let mut target = self.settings.clone();
                target.network = network;
                target.endpoint = target
                    .last_good(network)
                    .unwrap_or_else(|| connection::default_endpoint(network))
                    .to_owned();
                target.ca.clear();
                target.ca_sha256 = None;
                target.proxy.clear();
                self.open_picker_after_prepare = true;
                return self.prepare(target, true);
            }
            Ui::Instance(network, url) if self.picker.is_some() => {
                if self.switch_blocked() {
                    self.status = self
                        .language
                        .get("End the call first, then switch networks")
                        .into();
                    return Task::none();
                }
                let current_origin =
                    Api::parse_origin(&self.settings.endpoint, self.settings.network).ok();
                let target_origin = Api::parse_origin(&url, network).ok();
                if self.online.is_some()
                    && self.settings.network == network
                    && current_origin.is_some()
                    && current_origin == target_origin
                {
                    self.picker = None;
                    return Task::none();
                }
                let mut target = self.picker.clone().unwrap_or_else(|| self.settings.clone());
                target.network = network;
                target.endpoint = url;
                target.ca.clear();
                target.ca_sha256 = None;
                target.proxy.clear();
                return self.apply_route(target);
            }
            Ui::AddServer(network) if self.picker.is_some() => return self.add_server(network),
            Ui::SwitchNetwork => {
                let other = match self.settings.network {
                    Network::Clear => Network::Ygg,
                    Network::Ygg => Network::Clear,
                };
                if self.switch_blocked() {
                    self.status = self
                        .language
                        .get("End the call first, then switch networks")
                        .into();
                } else {
                    self.dialogs.push(Dialog::SwitchNetwork(other));
                }
            }
            Ui::ConfirmSwitchNetwork(network) if matches!(self.dialogs.last(), Some(Dialog::SwitchNetwork(target)) if *target == network) =>
            {
                self.dialogs.pop();
                if self.switch_blocked() {
                    self.status = self
                        .language
                        .get("End the call first, then switch networks")
                        .into();
                    return Task::none();
                }
                let mut target = self.settings.clone();
                target.network = network;
                target.endpoint = target
                    .last_good(network)
                    .unwrap_or_else(|| connection::default_endpoint(network))
                    .to_owned();
                target.ca.clear();
                target.ca_sha256 = None;
                target.proxy.clear();
                self.open_picker_after_prepare = true;
                return self.prepare(target, true);
            }
            Ui::CancelConnection if self.online.is_none() => {
                self.connection_task.take();
                self.generation = self.generation.wrapping_add(1);
                self.startup = Startup::Choose;
                self.busy = false;
                self.target = None;
                self.picker = None;
                self.prepared = None;
                self.open_picker_after_prepare = false;
                self.server_url.clear();
                self.status.clear();
            }
            Ui::RetryConnection if matches!(self.startup, Startup::Failed(_)) => {
                self.open_picker_after_prepare = false;
                if let Some(target) = self.target.clone() {
                    return self.prepare(target, false);
                }
            }
            Ui::ConnectionProgress(gen, message) if gen == self.generation => {
                if matches!(self.startup, Startup::Preparing(..)) {
                    self.startup = Startup::Preparing(message);
                }
            }
            Ui::ConnectionFallback(gen, network, endpoint)
                if gen == self.generation && matches!(self.startup, Startup::Preparing(..)) =>
            {
                if let Some(target) = &mut self.target {
                    target.network = network;
                    target.endpoint = endpoint;
                }
                self.startup = Startup::Preparing("Checking the fallback instance…");
            }
            Ui::Prepared(gen, target, result) if gen == self.generation => {
                self.connection_task.take();
                return self.finish_preparation(target, result);
            }
            Ui::Restored(gen, result) if gen == self.generation => {
                self.connection_task.take();
                self.startup = Startup::Ready;
                self.busy = false;
                if let Some(online) = result {
                    self.settings.remember = true;
                    self.username = online.session.username.clone();
                    return self.authenticated(Ok(online));
                }
            }
            Ui::Watchdog(gen, socket, healthy)
                if gen == self.generation && socket == self.socket_generation =>
            {
                self.watchdog_pending = false;
                self.watchdog_failures = if healthy || self.switch_blocked() {
                    0
                } else {
                    self.watchdog_failures.saturating_add(1)
                };
                if self.watchdog_failures >= 2 {
                    return self.recover_node();
                }
            }
            Ui::Recovered(gen, socket, candidate)
                if gen == self.generation && socket == self.socket_generation =>
            {
                self.recovery_task.take();
                self.watchdog_failures = 0;
                if let Some(candidate) = candidate.filter(|_| !self.connected && !self.switch_blocked()) {
                    return self.use_transport(candidate);
                }
            }
            Ui::Discover if !self.discovering => {
                let source = self
                    .prepared
                    .as_ref()
                    .map(|p| (p.api.network(), p.api.clone()))
                    .or_else(|| {
                        Api::new(belka_protocol::CLEARNET, Network::Clear, "", &[])
                            .ok()
                            .map(|api| (Network::Clear, api))
                    });
                if let Some((network, api)) = source {
                    self.discovering = true;
                    let revision = self.discovery_generation;
                    let origin = api.origin().to_owned();
                    return Task::perform(
                        async move { Arc::new(belka_api::discover_sources(&api).await) },
                        move |lists| Ui::Discovered(revision, network, origin.clone(), lists),
                    );
                }
            }
            Ui::Discovered(revision, network, origin, lists)
                if revision == self.discovery_generation =>
            {
                self.discovering = false;
                self.instances =
                    connection::instances(self.store.as_deref(), network, &origin, &lists);
            }
            Ui::Theme(theme) => {
                self.settings.theme = theme;
                self.save();
            }
            Ui::Square(square) => {
                self.settings.square = square;
                self.save();
            }
            Ui::Mute(mute) => {
                self.settings.mute = mute;
                self.save();
            }
            Ui::NotificationSound(enabled) => {
                self.settings.notification_sound = enabled;
                self.save();
            }
            Ui::Autoplay(autoplay) => {
                self.settings.autoplay = autoplay;
                self.save();
            }
            Ui::NoiseSuppression(enabled) => {
                self.settings.noise_suppression = enabled;
                self.controls.noise.store(enabled, Ordering::Relaxed);
                self.save();
            }
            Ui::PushToTalk(enabled) => {
                self.settings.push_to_talk = enabled;
                if !enabled {
                    self.controls.ptt_held.store(false, Ordering::Relaxed);
                }
                self.controls.push_to_talk.store(enabled, Ordering::Relaxed);
                self.save();
            }
            Ui::Ptt(held) => {
                let allow = self.settings.push_to_talk
                    && self.window_focused
                    && self
                        .call
                        .as_ref()
                        .is_some_and(|call| call.phase == CallPhase::Active)
                    && self.dialogs.is_empty()
                    && self.show_profile.is_none()
                    && self.panel == Panel::Chat
                    && self.connected;
                if !held || allow {
                    self.controls
                        .ptt_held
                        .store(held && allow, Ordering::Relaxed);
                }
            }
            Ui::AdminWeekly(value) => self.adm_weekly = value,
            Ui::AdminAutoUpdate(value) => self.adm_auto_update = value,
            Ui::AdminWebrtc(value) => self.adm_webrtc = value,
            Ui::Language(language) => {
                self.settings.language = language.to_owned();
                self.language = Language::from_code(language);
                self.save();
            }
            Ui::Select(id, label) => return self.select(id, label),
            Ui::Home => {
                self.server = None;
                self.channels.clear();
                self.roles.clear();
                self.clear_chat();
            }
            Ui::Server(id) => {
                self.server = Some(id);
                self.channels.clear();
                self.roles.clear();
                self.role_name.clear();
                self.role_color.clear();
                self.console_loaded = None;
                self.console_members.clear();
                self.pending_auto_open_channel = true;
                self.clear_chat();
                return Task::batch([self.load_channels(id), self.load_roles(id)]);
            }
            Ui::Channels(gen, id, result) if gen == self.generation && self.server == Some(id) => {
                self.console_loading = false;
                match result {
                    Ok(channels) => {
                        self.channels = channels;
                        self.console_error.clear();
                        self.console_status.clear();
                        if self.pending_auto_open_channel {
                            self.pending_auto_open_channel = false;
                            if let Some(first) = self
                                .channels
                                .iter()
                                .find(|channel| channel.kind != "voice")
                                .cloned()
                            {
                                return self.select(first.id, format!("# {}", first.name));
                            }
                        }
                    }
                    Err(e) => {
                        if matches!(self.dialogs.last(), Some(Dialog::ServerConsole(_))) {
                            self.console_error = e;
                        } else {
                            self.status = e;
                        }
                    }
                }
            }
            Ui::Latest(gen, rev, result) if gen == self.generation && rev == self.list_revision => {
                match result {
                    Ok(items) => {
                        self.conversations = items;
                        self.sort_conversations();
                    }
                    Err(e) => {
                        self.status_error = true;
                        self.status = e;
                    }
                }
            }
            Ui::Lists(gen, lists) if gen == self.generation => {
                if let Some(profile) = &lists.profile {
                    self.presence.insert(
                        profile.id,
                        Presence {
                            user_id: profile.id,
                            online: true,
                            status: profile.presence_status.clone(),
                            raw_status: Some(profile.presence_status.clone()),
                        },
                    );
                    if self.panel != Panel::Settings || !self.bio_dirty {
                        self.bio = profile.bio.clone();
                        if self.panel == Panel::Settings {
                            self.bio_editor =
                                iced::widget::text_editor::Content::with_text(&self.bio);
                        }
                    }
                    if self.panel != Panel::Settings || !self.dm_policy_dirty {
                        self.dm_policy = profile.dm_policy.clone();
                    }
                    if self.nickname.trim().is_empty() {
                        self.nickname = profile.display_name.clone();
                    }
                }
                let invite = (self.call.is_none())
                    .then(|| lists.calls.first().cloned())
                    .flatten();
                let mut active_members = HashMap::new();
                let active_calls: Vec<(i64, bool)> = lists
                    .active_calls
                    .iter()
                    .filter_map(|row| {
                        let id = row.get("id").and_then(Value::as_i64)?;
                        if let Some(members) = row.get("members") {
                            if let Ok(users) = serde_json::from_value::<
                                Vec<belka_protocol::VoiceUser>,
                            >(members.clone())
                            {
                                active_members.insert(id, users);
                            }
                        }
                        Some((
                            id,
                            row.get("group").and_then(Value::as_bool).unwrap_or(false),
                        ))
                    })
                    .collect();
                self.available_calls = active_calls.into_iter().collect();
                if let Some(call) = &mut self.call {
                    if call.phase == CallPhase::Outgoing && lists.active_calls.iter().any(|row|
                        row.get("id").and_then(Value::as_i64) == Some(call.room)
                        && row.get("active").and_then(Value::as_bool) == Some(true)
                        && row.get("participating").and_then(Value::as_bool) == Some(true)) {
                        call.phase = CallPhase::Active;
                        let room = call.room;
                        self.call_notice = None;
                        self.join(room);
                    }
                }
                self.available_call_members = active_members;
                self.lists = lists;
                let admin_task = self.maybe_check_admin_updates();
                if let Some(invite) = invite {
                    let incoming = self.incoming(&invite, false);
                    return Task::batch([admin_task, incoming]);
                }
                return admin_task;
            }
            Ui::GetConfig => return self.get_config(),
            Ui::Configure(gen, Some(config)) if gen == self.generation => {
                self.message_limit = config.limit();
                self.rtc_config = config;
                self.sync_rtc();
            }
            Ui::Loaded(gen, rev, id, older, result)
                if gen == self.generation && rev == self.revision && self.room() == Some(id) =>
            {
                self.loading = false;
                match result {
                    Ok((messages, floor, weekly)) => {
                        if !older {
                            let previous_first = self.messages.first().map(|m| m.wire.id);
                            if floor > self.history_floor {
                                if previous_first.is_some_and(|first| first < floor) {
                                    self.history_reset_at = Some(Instant::now());
                                }
                                self.history_floor = floor;
                            }
                            self.weekly_history = weekly;
                            self.older_available = weekly && messages.len() == 100;
                        } else {
                            self.older_available = messages.len() == 100;
                        }
                        let mut floor = self.history_floor;
                        // A stale local/weekly floor must never blank a chat
                        // whose server still returns readable messages.
                        if !older
                            && !messages.is_empty()
                            && messages.iter().all(|item| item.wire.id < floor)
                        {
                            self.history_floor = 0;
                            floor = 0;
                        }
                        let mut preview_tasks = Vec::new();
                        for item in messages {
                            if item.wire.id < floor {
                                continue;
                            }
                            // Превью приглашений догружаем отдельными задачами,
                            // не задерживая показ уже полученной истории.
                            for code in &item.invite_codes {
                                if !self.invite_previews.contains_key(code) {
                                    preview_tasks.push(self.load_preview(code.clone()));
                                }
                            }
                            self.insert_message(item);
                        }
                        if !older {
                            if let Some(last) = self.messages.last() {
                                self.conversation_activity.insert(id, last.wire.created_at);
                                self.sort_conversations();
                            }
                        }
                        let mut tasks = Vec::new();
                        if !older {
                            tasks.push(scrollable::snap_to(message_scroll(), scrollable::RelativeOffset::END));
                        }
                        tasks.extend(preview_tasks);
                        return Task::batch(tasks);
                    }
                    Err(e) => self.message_status = e,
                }
            }
            Ui::Members(gen, id, result)
                if gen == self.generation && self.room() == Some(id) =>
            {
                if let Ok(members) = result {
                    self.members = members;
                }
            }
            Ui::More => {
                if let Some(id) = self.room() {
                    return self.load_chat(id, true);
                }
            }
            Ui::MessagesScrolled(relative_y) => {
                if relative_y > 0.04 {
                    self.messages_scrolled_armed = true;
                } else if relative_y <= 0.015
                    && self.messages_scrolled_armed
                    && self.older_available
                    && !self.loading
                    && !self.messages.is_empty()
                {
                    self.messages_scrolled_armed = false;
                    return self.update(Ui::More);
                }
            }
            Ui::WindowId(id) => {
                self.window_id = id;
            }
            Ui::WindowDrag => {
                if let Some(id) = self.window_id {
                    return iced::window::drag(id);
                }
            }
            Ui::WindowMinimize => {
                if let Some(id) = self.window_id {
                    return iced::window::minimize(id, true);
                }
            }
            Ui::WindowMaximize => {
                if let Some(id) = self.window_id {
                    let maximized = !self.window_maximized;
                    self.window_maximized = maximized;
                    return iced::window::maximize(id, maximized);
                }
            }
            Ui::WindowClose => {
                // Cancel startup/recovery and release the owned Ygg helper before closing.
                if let Some(node) = self.prepared.as_ref().and_then(|prepared| prepared.node.as_ref()) {
                    node.stop();
                }
                self.reset();
                self.prepared = None;
                if let Some(id) = self.window_id {
                    return iced::window::close(id);
                }
            }
            Ui::Send => {
                self.message_status.clear();
                return self.send();
            }
            Ui::SentDraft(gen, id, draft, reply, result) if gen == self.generation => {
                self.sending = false;
                if let Err(e) = result {
                    if self.room() == Some(id) {
                        self.draft = if self.draft.is_empty() { draft } else { format!("{}\n{}", draft, self.draft) };
                        if self.reply.is_none() { self.reply = reply; }
                    } else {
                        let (next, next_reply) = self.drafts.remove(&id).unwrap_or_default();
                        let restored = if next.is_empty() { draft } else { format!("{}\n{}", draft, next) };
                        self.drafts.insert(id, (restored, next_reply.or(reply)));
                    }
                    self.message_status = e.clone();
                    self.status = e;
                    return self.mute_time();
                }
                self.message_retries.remove(&id);
                self.message_status.clear();
                if self.room() == Some(id) {
                    if !self.connected {
                        return self.load_chat(id, false);
                    }
                }
            }
            Ui::Read(gen) if gen == self.generation => return self.refresh(),
            Ui::MuteTime(gen, seconds) if gen == self.generation => {
                self.mute_until =
                    (seconds > 0).then(|| Instant::now() + Duration::from_secs(seconds.min(86400)));
                if let Some(until) = self.mute_until {
                    return Task::perform(
                        async move {
                            tokio::time::sleep_until(until.into()).await;
                        },
                        move |_| Ui::Noop,
                    );
                }
            }
            Ui::Ws(gen, socket, update)
                if gen == self.generation && socket == self.socket_generation =>
            {
                return self.server_event(&update)
            }
            Ui::Alternate(gen, socket, candidate)
                if gen == self.generation && socket == self.socket_generation =>
            {
                self.alternate_pending = false;
                self.alternate_task.take();
                if let Some(prepared) = candidate.filter(|_| !self.connected) {
                    if self.call.is_some() {
                        self.swap_guard = Some(Instant::now());
                    }
                    return self.use_transport(prepared);
                }
            }
            Ui::Run(action) => return self.action(action),
            Ui::Finished(gen, result) if gen == self.generation => {
                if self.account_deleting {
                    match result {
                        Ok(_) => {
                            self.account_deleting = false;
                            self.pending_profile_delete = None;
                            let previous = self.online.clone();
                            let network = self.settings.network;
                            self.disallow_restoration();
                            self.reset();
                            self.status = self.language.get("Account deleted").into();
                            return previous.map_or_else(Task::none, |online| {
                                Task::perform(forget_saved(network, online), |_| Ui::Noop)
                            });
                        }
                        Err(e) => {
                            let lower = e.to_lowercase();
                            if self.delete_totp.is_empty()
                                && (lower.contains("totp")
                                    || lower.contains("2fa")
                                    || lower.contains("two-factor")
                                    || lower.contains("two factor"))
                            {
                                self.account_deleting = false;
                                self.dialogs.push(Dialog::Prompt(PromptState {
                                    action: PromptAction::SelfDeleteTotp,
                                    value: String::new(),
                                }));
                            } else {
                                self.account_deleting = false;
                                self.delete_totp = Zeroizing::default();
                                self.status = e;
                            }
                            return Task::none();
                        }
                    }
                }
                let action_ok = result.is_ok();
                self.profile_action_pending = false;
                self.badge_review_pending = None;
                if let Some((new_status, previous)) = self.pending_presence.take() {
                    if action_ok {
                        if let Some(profile) = Arc::make_mut(&mut self.lists).profile.as_mut() {
                            profile.presence_status = new_status.to_owned();
                        }
                        if let Some(id) = self.mine() {
                            self.presence.insert(
                                id,
                                Presence {
                                    user_id: id,
                                    online: true,
                                    status: new_status.to_owned(),
                                    raw_status: Some(new_status.to_owned()),
                                },
                            );
                        }
                    } else {
                        self.presence_previous = Some(previous.clone());
                        if let Some(profile) = Arc::make_mut(&mut self.lists).profile.as_mut() {
                            profile.presence_status = previous.clone();
                        }
                        if let Some(id) = self.mine() {
                            self.presence.insert(
                                id,
                                Presence {
                                    user_id: id,
                                    online: true,
                                    status: previous.clone(),
                                    raw_status: Some(previous),
                                },
                            );
                        }
                    }
                }
                let finished_err = result.as_ref().err().cloned();
                let was_admin_action = self.pending_admin_action;
                let was_badge_review = self.badge_review_pending.is_some();
                if let Some(e) = finished_err.clone() {
                    self.pending_success = None;
                    self.reaction_pending = None;
                    self.pending_profile_save = false;
                    self.pending_admin_action = false;
                    self.status_error = true;
                    if self.pending_join_server {
                        self.pending_join_server = false;
                    }
                    self.pending_leave_server = None;
                    if self.cleanup_pending {
                        self.cleanup_pending = false;
                    }
                    self.console_status.clear();
                    match self.dialogs.last() {
                        Some(Dialog::ServerConsole(_)) => {
                            self.console_loading = false;
                            self.console_error = e.clone();
                        }
                        Some(Dialog::PatchNotes) => {
                            self.patch_error = e.clone();
                        }
                        Some(Dialog::BadgeRequests) => {
                            self.badge_error = e.clone();
                        }
                        Some(Dialog::PublicServers) => {
                            self.public_error = e.clone();
                        }
                        Some(Dialog::Donation) | Some(Dialog::ConfigurePayment) => {
                            self.donation_error = e.clone();
                        }
                        _ => {}
                    }
                    if self.pending_profile_save {
                        self.settings_status = e.clone();
                        self.settings_status_at = Some(Instant::now());
                    }
                    if was_admin_action {
                        self.admin_status = e;
                    }
                    // keep global status for toast unless inline targeted
                } else if let Some(key) = self.pending_success.take() {
                    self.status_error = false;
                    self.status = self.language.get(key).into();
                    if key == "Limits saved" {
                        self.admin_status = self.status.clone();
                    }
                    if key == "Saved" {
                        self.bio_dirty = false;
                        self.dm_policy_dirty = false;
                        self.settings_status = self.language.get("Saved").into();
                        self.settings_status_at = Some(Instant::now());
                    }
                    if self.pending_admin_action {
                        self.admin_status = self.language.get(key).into();
                    }
                    if key == "Patch note saved" {
                        self.patch_edit_id = None;
                        self.patch_edit_body.clear();
                        self.patch_editor = iced::widget::text_editor::Content::new();
                        self.patch_error.clear();
                    }
                }
                if self.pending_profile_save && finished_err.is_none() {
                    self.pending_profile_save = false;
                }
                if self.pending_admin_action && finished_err.is_none() {
                    self.pending_admin_action = false;
                }
                self.pending_member_role = None;
                self.pending_moderation = None;
                if finished_err.is_some() {
                    self.pending_channel_create = false;
                }
                if self.pending_channel_create {
                    if finished_err.is_none() {
                        self.channel_name.clear();
                        self.channel_kind = "text".into();
                    }
                    self.pending_channel_create = false;
                }
                if finished_err.is_none()
                    && matches!(self.dialogs.last(), Some(Dialog::ServerConsole(_)))
                {
                    self.console_status = self.status.clone();
                }
                if action_ok {
                    if let Some(id) = self.pending_profile_delete.take() {
                        if self
                            .show_profile
                            .as_ref()
                            .is_some_and(|profile| profile.id == id)
                        {
                            self.show_profile = None;
                        }
                    }
                }
                match result {
                    Ok(Some((id, title))) => {
                        if self.pending_join_server {
                            self.pending_join_server = false;
                            self.dialogs.clear();
                            let server_task = self.update(Ui::Server(id));
                            return Task::batch([self.refresh(), self.directory(), server_task]);
                        }
                        return Task::batch([
                            self.select(id, title),
                            self.refresh(),
                            self.directory(),
                        ]);
                    }
                    Ok(None) => {
                        let mut tasks = vec![self.refresh(), self.directory(), self.get_config()];
                        if self.pending_join_server {
                            self.pending_join_server = false;
                            self.dialogs.clear();
                        }
                        if let Some(server_id) = self.pending_leave_server.take() {
                            let active_in_server = self.active.as_ref().is_some_and(|(room, _)| {
                                self.channels.iter().any(|channel| channel.id == *room)
                            });
                            let call_in_server = self.call.as_ref().is_some_and(|call| {
                                !call.direct
                                    && self.channels.iter().any(|channel| channel.id == call.room)
                            });
                            if self.server == Some(server_id) {
                                if call_in_server {
                                    self.hangup();
                                }
                                self.server = None;
                                self.channels.clear();
                                self.roles.clear();
                                self.console_members.clear();
                                self.console_loaded = None;
                                if active_in_server {
                                    self.clear_chat();
                                }
                            }
                            self.dialogs.clear();
                        }
                        if self.refresh_search_on_finish {
                            self.refresh_search_on_finish = false;
                            if !self.search.trim().is_empty() {
                                tasks.push(self.search());
                            }
                        }
                        if let Some(id) = self.server {
                            tasks.push(self.load_channels(id));
                            tasks.push(self.load_roles(id));
                        }
                        if self.cleanup_pending {
                            self.cleanup_pending = false;
                            self.messages.clear();
                            if let Some(room) = self.room() {
                                tasks.push(self.load_chat(room, false));
                            }
                        }
                        if let Some(id) = self.show_profile.as_ref().map(|profile| profile.id) {
                            self.profile_requested = Some(id);
                            tasks.push(self.load_profile(id));
                        }
                        if let Some(message_id) = self.reaction_pending.take() {
                            tasks.push(self.load_reactions(message_id));
                        }
                        if was_badge_review {
                            if let Some(id) = self.mine() {
                                tasks.push(self.load_profile(id));
                            }
                            if let Some(profile) = self.lists.profile.as_ref() {
                                let _ = profile;
                            }
                        }
                        match self.dialogs.last() {
                            Some(Dialog::PatchNotes) => tasks.push(self.load_patch_notes()),
                            Some(Dialog::PublicServers) => tasks.push(self.load_public_servers()),
                            Some(Dialog::BadgeRequests) => tasks.push(self.load_badge_requests()),
                            Some(Dialog::Donation) | Some(Dialog::ConfigurePayment) => {
                                tasks.push(self.load_donation());
                            }
                            Some(Dialog::ServerConsole(tab)) => {
                                if let Some(id) = self.server {
                                    match tab {
                                        ConsoleTab::Members => {
                                            tasks.push(self.load_console_members(id))
                                        }
                                        ConsoleTab::Roles => tasks.push(self.load_roles(id)),
                                        ConsoleTab::Channels => tasks.push(self.load_channels(id)),
                                        ConsoleTab::Overview => {}
                                    }
                                }
                            }
                            _ => {}
                        }
                        return Task::batch(tasks);
                    }
                    Err(e) => self.status = e,
                }
            }
            Ui::Search => return self.search(),
            Ui::SearchTimer(generation) if generation == self.search_generation => {
                return self.search()
            }
            Ui::Found(gen, query, result)
                if gen == self.generation && self.search.trim() == query =>
            {
                self.search_loading = false;
                match result {
                    Ok(found) => {
                        if gen == self.generation && self.search.trim() == query {
                            self.found = found;
                            self.found_query = query;
                        }
                    }
                    Err(e) => {
                        self.status_error = true;
                        self.status = e;
                    }
                }
            }
            Ui::Roster => self.show_roster = !self.show_roster,
            Ui::Resized(width, height) => {
                self.window_width = width.max(320.0);
                self.window_height = height.max(320.0);
            }
            Ui::AllowNotifications => {
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(|| {
                            notify_rust::Notification::new()
                                .appname("Belka")
                                .summary("Belka")
                                .body("Notifications enabled")
                                .show()
                                .is_ok()
                        })
                        .await
                        .unwrap_or(false)
                    },
                    Ui::NotificationsChecked,
                );
            }
            Ui::NotificationsChecked(ok) => {
                self.settings.mute = !ok;
                self.save();
                self.status_error = !ok;
                self.status = self
                    .language
                    .get(if ok {
                        "Notifications enabled"
                    } else {
                        "Notifications denied"
                    })
                    .into();
            }
            Ui::DmPolicyChoice(policy) => {
                self.dm_policy = if policy == "friends" {
                    "friends".into()
                } else {
                    "all".into()
                };
                self.dm_policy_dirty = true;
                self.status.clear();
            }
            Ui::BioEditorAction(action) => {
                self.bio_editor.perform(action);
                self.bio = self.bio_editor.text().chars().take(100).collect();
                self.bio_dirty = true;
            }
            Ui::PatchBodyAction(action) => {
                self.patch_editor.perform(action);
                self.patch_body = self.patch_editor.text().chars().take(20_000).collect();
            }
            Ui::PatchEditAction(action) => {
                self.patch_edit_editor.perform(action);
                self.patch_edit_body = self.patch_edit_editor.text().chars().take(20_000).collect();
            }
            Ui::PatchEditOpen(id) => {
                if let Some(note) = self.patch_notes.iter().find(|note| note.id == id) {
                    self.patch_edit_id = Some(id);
                    self.patch_edit_body = note.body.clone();
                    self.patch_edit_editor =
                        iced::widget::text_editor::Content::with_text(&note.body);
                }
            }
            Ui::PatchEditInput(value) => {
                self.patch_edit_body = value.chars().take(20_000).collect();
            }
            Ui::PatchEditCancel => {
                self.patch_edit_id = None;
                self.patch_edit_body.clear();
            }
            Ui::PatchEditSave => {
                let Some(id) = self.patch_edit_id else {
                    return Task::none();
                };
                let body = self.patch_edit_body.trim().to_owned();
                if body.is_empty() {
                    return Task::none();
                }
                return self.action(Action::PatchNoteSave(id, body));
            }
            Ui::InvitePreviewForJoin(gen, code, result) if gen == self.generation => {
                self.join_preview_pending = false;
                match result {
                    Ok(preview) => {
                        self.dialogs.push(Dialog::JoinInvite { code, preview });
                    }
                    Err(e) => self.status = e,
                }
            }
            Ui::CameraDevices(gen, devices) if gen == self.generation => {
                self.camera_devices = devices;
            }
            Ui::Profile(id, anchor) => {
                if self
                    .show_profile
                    .as_ref()
                    .is_some_and(|profile| profile.id == id)
                    || self.profile_requested == Some(id)
                {
                    self.show_profile = None;
                    self.profile_requested = None;
                    return Task::none();
                }
                if self.online.is_some() {
                    self.profile_anchor = anchor;
                    self.profile_anchor_pos = cursor_position();
                    self.profile_requested = Some(id);
                    self.show_profile = None;
                    return self.load_profile(id);
                }
            }
            Ui::ProfileLoaded(gen, id, result)
                if gen == self.generation && self.profile_requested == Some(id) =>
            {
                match result {
                    Ok(profile) => {
                        self.profile_requested = None;
                        self.show_profile = Some(profile);
                    }
                    Err(e) => {
                        self.profile_requested = None;
                        self.status = e;
                    }
                }
            }
            Ui::Close => {
                // Escape/outside-click closes only the top modal. Nested
                // prompts return to the window underneath them.
                if let Some(dialog) = self.dialogs.pop() {
                    if matches!(dialog, Dialog::Totp { .. }) {
                        self.password = Zeroizing::default();
                        self.totp = Zeroizing::default();
                    }
                    if matches!(dialog, Dialog::AddServer) {
                        self.server_url.clear();
                    }
                    if matches!(dialog, Dialog::Attach) {
                        self.pending_upload_path = None;
                    }
                    return Task::none();
                }
                if self.show_profile.take().is_some() {
                    self.profile_requested = None;
                    return Task::none();
                }
                if self.picker.is_some() {
                    self.picker = None;
                    return Task::none();
                }
                if matches!(self.startup, Startup::Preparing(..) | Startup::Restoring) {
                    return self.update(Ui::CancelConnection);
                }
                if self.panel == Panel::Settings {
                    self.panel = Panel::Chat;
                }
            }
            Ui::Focus(focused) => {
                self.window_focused = focused;
                if focused {
                    let read = self.mark_read();
                    let clicks = self.update(Ui::Tick);
                    return Task::batch([read, clicks]);
                }
                self.controls.ptt_held.store(false, Ordering::Relaxed);
            }
            Ui::Reply(reply) => self.reply = Some(reply),
            Ui::Unreply => self.reply = None,
            Ui::Jump(id) => {
                if let Some(index) = self.messages.iter().position(|m| m.wire.id == id) {
                    self.highlight = Some(id);
                    self.highlight_since = Some(Instant::now());
                    let center = (index as f32 + 0.5) / self.messages.len().max(1) as f32;
                    let y = (center * 1.08).clamp(0.0, 1.0);
                    return scrollable::snap_to(
                        message_scroll(),
                        scrollable::RelativeOffset { x: 0.0, y },
                    );
                }
                self.status = self
                    .language
                    .get("Message is not loaded — load older messages")
                    .into();
            }
            Ui::Attach => {
                if self.room().is_some() && !self.uploading {
                    self.message_status.clear();
                    let gen = self.generation;
                    return Task::perform(
                        async move {
                            rfd::AsyncFileDialog::new()
                                .pick_file()
                                .await
                                .map(|file| file.path().to_owned())
                        },
                        move |path| Ui::FilePicked(gen, path),
                    );
                }
            }
            Ui::FilePicked(gen, path) if gen == self.generation => {
                if let Some(path) = path {
                    self.pending_upload_path = Some(path);
                    self.dialogs.push(Dialog::Attach);
                }
            }
            Ui::Upload => {
                if matches!(self.dialogs.last(), Some(Dialog::Attach)) {
                    self.dialogs.pop();
                }
                return self.upload();
            }
            Ui::Uploaded(gen, id, result) if gen == self.generation && self.room() == Some(id) => {
                self.uploading = false;
                self.upload_progress = 0.0;
                match result {
                    Ok(Some(text)) => {
                        self.message_status.clear();
                        self.draft = text;
                        return self.send();
                    }
                    Ok(None) => {
                        self.message_status.clear();
                    }
                    Err(e) => {
                        self.message_status = e.clone();
                        self.status = e;
                    }
                }
            }
            Ui::Link(url) if external_link(&url) => {
                let opened = open::that_detached(&url).is_ok();
                if !opened {
                    self.status_error = true;
                    self.status = self.language.get("Could not open link").into();
                }
            }
            Ui::PlayVoice(id) => return self.voice_clip(id),
            Ui::RecordVoice | Ui::StartRecording if self.can_record_voice() => {
                return self.record_voice()
            }
            Ui::FinishRecording(send) => {
                if let Some(recording) = self.stop_recording.take() {
                    let _ = recording.send(send);
                }
                self.recording_since = None;
            }
            Ui::VoiceSent(gen, sequence, room, result) if gen == self.generation => {
                if sequence == self.recording_sequence {
                    self.recording_since = None;
                    self.stop_recording = None;
                }
                match result {
                    Ok(true) if self.room() == Some(room) && !self.connected => {
                        return self.load_chat(room, false)
                    }
                    Err(error) if self.room() == Some(room) => self.status = error,
                    _ => {}
                }
            }
            Ui::VoiceClip(gen, sequence, id, result)
                if gen == self.generation
                    && sequence == self.playback_sequence
                    && self.voice_loading == Some(id) =>
            {
                self.voice_loading = None;
                match result {
                    Ok(bytes) => {
                        self.playing = Some(id);
                        self.voice_errors.remove(&id);
                        let (stop, rx) = oneshot::channel();
                        self.stop_sound = Some(stop);
                        let api = self.online.as_ref().map(|online| online.api.clone());
                        let own = self.voice_owner(id) == self.mine();
                        return Task::perform(
                            async move {
                                let finished = belka_media::play_until_end(bytes, rx).await;
                                if finished && !own {
                                    if let Some(api) = api {
                                        let _ = post_empty(
                                            &api,
                                            &format!("/voice-messages/{id}/listened"),
                                        )
                                        .await;
                                    }
                                }
                                finished
                            },
                            move |finished| Ui::VoicePlayed(gen, sequence, id, finished),
                        );
                    }
                    Err(e) => {
                        self.playing = None;
                        self.stop_sound = None;
                        self.voice_errors.insert(id, e);
                    }
                }
            }
            Ui::VoicePlayed(gen, sequence, id, finished)
                if gen == self.generation
                    && sequence == self.playback_sequence
                    && self.playing == Some(id) =>
            {
                self.playing = None;
                self.stop_sound = None;
                if finished {
                    self.voice_played.insert(id);
                    if self.settings.autoplay && self.voice_owner(id) != self.mine() {
                        if let Some(next) = self.next_unplayed_voice(id) {
                            return self.voice_clip(next);
                        }
                    }
                }
            }
            Ui::DismissAdminUpdate => {
                self.admin_update_notice = None;
            }
            Ui::AdminUpdateBanner(gen, result) if gen == self.generation => {
                self.admin_update_pending = false;
                if let Ok(info) = result {
                    let mut parts = Vec::new();
                    if info.server_update {
                        parts.push(format!(
                            "{}: {}",
                            self.language.get("New Belka server version available"),
                            info.server_latest.clone().unwrap_or_default()
                        ));
                    }
                    if info.apk_update {
                        parts.push(format!(
                            "{}: {}",
                            self.language.get("New Android app version available"),
                            info.apk_latest
                                .as_ref()
                                .map(|version| version.version_name.clone())
                                .unwrap_or_default()
                        ));
                    }
                    if !parts.is_empty() {
                        self.admin_update_notice = Some((parts, Instant::now()));
                    }
                }
            }
            Ui::CheckUpdate => {
                if let Some(online) = &self.online {
                    let api = online.api.clone();
                    let gen = self.generation;
                    return Task::perform(
                        async move { api.get("/admin/update-check?force=1").await.map_err(error) },
                        move |result| Ui::Checked(gen, result),
                    );
                }
            }
            Ui::Checked(gen, result) if gen == self.generation => match result {
                Ok(check) => self.check = Some(check),
                Err(e) => self.status = e,
            },
            Ui::TotpSettings => {
                let Some(profile) = &self.lists.profile else {
                    return Task::none();
                };
                self.status.clear();
                self.totp_status.clear();
                self.password = Zeroizing::default();
                self.totp = Zeroizing::default();
                self.dialogs.push(Dialog::Totp {
                    enabled: profile.totp_enabled,
                    secret: None,
                });
            }
            Ui::GroupInvite(room) if self.room() == Some(room) => {
                self.group_user.clear();
                self.dialogs.push(Dialog::InviteGroup(room));
            }
            Ui::ConfigureTotp(action) => return self.configure_totp(action),
            Ui::TotpConfigured(gen, result) if gen == self.generation => {
                self.totp_busy = false;
                match result {
                    Ok(Some(value)) => {
                        self.totp_status.clear();
                        if let Some(Dialog::Totp { secret, .. }) = self.dialogs.last_mut() {
                            *secret = Some(value);
                        }
                    }
                    Ok(None) => {
                        let enabled = !self.totp_was_disable;
                        if let Some(profile) = Arc::make_mut(&mut self.lists).profile.as_mut() {
                            profile.totp_enabled = enabled;
                        }
                        if matches!(self.dialogs.last(), Some(Dialog::Totp { .. })) {
                            self.dialogs.pop();
                        }
                        self.password = Zeroizing::default();
                        self.totp = Zeroizing::default();
                        self.totp_status.clear();
                        self.status = self
                            .language
                            .get(if enabled {
                                "2FA enabled."
                            } else {
                                "2FA disabled."
                            })
                            .into();
                        if let Some(online) = &self.online {
                            let api = online.api.clone();
                            let control = self.start_control(api);
                            return Task::batch([control, self.directory()]);
                        }
                    }
                    Err(error) if matches!(self.dialogs.last(), Some(Dialog::Totp { .. })) => {
                        self.totp_status = error;
                    }
                    _ => {}
                }
            }
            Ui::Confirm(action) => self.dialogs.push(Dialog::Confirm(action)),
            Ui::ConfirmRun(action) => {
                if matches!(
                    self.dialogs.last(),
                    Some(
                        Dialog::Confirm(_)
                            | Dialog::DeleteChannelConfirm { .. }
                            | Dialog::DeleteServerConfirm { .. }
                            | Dialog::DeleteRoleConfirm { .. }
                            | Dialog::DeleteConversationConfirm { .. }
                            | Dialog::MemberModerationConfirm { .. }
                    )
                ) {
                    self.dialogs.pop();
                }
                if matches!(action, Action::DeleteAccount) {
                    self.account_deleting = true;
                }
                return self.action(action);
            }
            Ui::OpenDialog(dialog) => {
                return self.open_dialog(dialog);
            }
            Ui::OpenPrivacy(kind) => {
                #[cfg(target_os = "macos")]
                {
                    let url = match kind {
                        "camera" => "x-apple.systempreferences:com.apple.preference.security?Privacy_Camera",
                        _ => "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture",
                    };
                    let _ = std::process::Command::new("open").arg(url).spawn();
                }
                let _ = kind;
                return Task::none();
            }
            Ui::Keys => return self.keys(),
            Ui::GetKeys(gen, id, result) if gen == self.generation && self.room() == Some(id) => {
                match result {
                    Ok((keys, peers)) => {
                        self.key_rows = keys;
                        self.key_peers = peers;
                        self.dialogs.push(Dialog::Keys);
                    }
                    Err(e) => self.status = e,
                }
            }
            Ui::StartCall(id, label, direct) => self.start_call(id, label, direct),
            Ui::JoinAvailableCall(id, label, direct) => self.join_available_call(id, label, direct),
            Ui::Answer(accept) => return self.answer(accept),
            Ui::InviteAnswered(gen, id, server, channel, result)
                if gen == self.generation && self.call.as_ref().is_some_and(|c| c.room == id) =>
            {
                match result {
                    Ok(()) => {
                        self.join(id);
                        if let Some(server) = server {
                            self.server = Some(server);
                            if !channel.is_empty() {
                                self.active = Some((id, channel));
                            }
                            self.panel = Panel::Chat;
                            return Task::batch([self.load_channels(server), self.directory()]);
                        }
                        return self.directory();
                    }
                    Err(e) => {
                        self.stop_call();
                        self.status = e;
                    }
                }
            }
            Ui::ReturnToCall => {
                if let Some(call) = &self.call {
                    let (room, label) = (call.room, call.label.clone());
                    self.panel = Panel::Chat;
                    if self
                        .conversations
                        .iter()
                        .any(|conversation| conversation.id == room)
                    {
                        return self.select(room, label);
                    }
                    self.active = Some((room, label));
                }
            }
            Ui::InviteDeclined(gen, result) if gen == self.generation => {
                if let Err(e) = result {
                    self.status = e;
                }
            }
            Ui::Hangup => self.hangup(),
            Ui::Mic => {
                self.controls.muted.fetch_xor(true, Ordering::Relaxed);
                self.update_controls();
            }
            Ui::Deafen => {
                self.controls.deafened.fetch_xor(true, Ordering::Relaxed);
                self.update_controls();
            }
            Ui::InviteCallFriend(username) => {
                if let Some(call) = &self.call {
                    if call.phase == CallPhase::Active && !username.is_empty() {
                        let (room, direct) = (call.room, call.direct);
                        if matches!(self.dialogs.last(), Some(Dialog::CallInvitePicker)) {
                            self.dialogs.pop();
                        }
                        if direct {
                            self.command(Command::CallAdd {
                                conversation_id: room,
                                username,
                            });
                            self.status = self.language.get("Invitation sent").into();
                        } else {
                            return self.action(Action::InviteToVoice(username));
                        }
                    }
                }
            }
            Ui::CallAdd => {
                let username = self.group_user.trim().to_owned();
                if let Some(call) = &self.call {
                    if !username.is_empty() && call.phase == CallPhase::Active {
                        self.command(Command::CallAdd {
                            conversation_id: call.room,
                            username,
                        });
                    }
                }
            }
            Ui::SwitchCamera => return self.switch_camera(),
            Ui::ToggleScreenAudio => {
                self.controls
                    .screen_audio
                    .fetch_xor(true, Ordering::Relaxed);
            }
            Ui::Hover(tile) => {
                if let Some(call) = &mut self.call {
                    call.hover_tile = tile;
                }
            }
            Ui::CallPanelHover(hovered) => {
                if let Some(call) = &mut self.call {
                    call.panel_hovered = hovered;
                }
            }
            Ui::ScreenFocus(next) => {
                if let Some(call) = &mut self.call {
                    if next.is_none() || call.screen_focus != next {
                        call.screen_focus = next;
                    }
                }
                self.send_screen_watch();
            }
            Ui::ZoomCamera(user) => {
                if let Some(call) = &mut self.call {
                    let key = (user, 1);
                    if !call.zoom.remove(&key) {
                        call.zoom.clear();
                        call.zoom.insert(key);
                    }
                }
            }
            Ui::StageCloseScreen => {
                if let Some(call) = &mut self.call {
                    call.screen_focus = None;
                }
                self.send_screen_watch();
            }
            Ui::StageCloseCamera => {
                if let Some(call) = &mut self.call {
                    call.camera_focus = None;
                    call.show_camera_grid = true;
                }
            }
            Ui::CaptureMonitor(monitor) => {
                if matches!(self.dialogs.last(), Some(Dialog::ScreenPicker)) {
                    self.dialogs.pop();
                }
                if let Some(call) = &mut self.call {
                    call.screen_monitor = monitor;
                }
                return self.capture(video::Source::Screen);
            }
            Ui::MixMute(user) => {
                if let Some(call) = &mut self.call {
                    call.playback.toggle_muted(user);
                }
                if matches!(self.dialogs.last(), Some(Dialog::ParticipantMenu(_))) {
                    self.dialogs.pop();
                }
            }
            Ui::MixVolume(user, delta) => {
                if let Some(call) = &mut self.call {
                    call.playback.change_volume(user, delta);
                }
            }
            Ui::MixVolumeAbs(user, volume) => {
                if let Some(call) = &mut self.call {
                    call.playback.set_volume(user, volume);
                }
            }
            Ui::ConsoleTab(tab) => {
                if let Some(Dialog::ServerConsole(current)) = self.dialogs.last_mut() {
                    *current = tab;
                }
                self.console_loading = false;
                self.console_error.clear();
                self.console_status.clear();
                match tab {
                    ConsoleTab::Overview => {
                        if let Some(server) = self
                            .server
                            .and_then(|id| self.lists.servers.iter().find(|server| server.id == id))
                        {
                            self.name = server.name.clone();
                        }
                    }
                    ConsoleTab::Members => {
                        if let Some(id) = self.server {
                            self.console_loading = true;
                            return Task::batch([
                                self.load_console_members(id),
                                self.load_roles(id),
                            ]);
                        }
                    }
                    ConsoleTab::Roles => {
                        if let Some(id) = self.server {
                            self.console_loading = true;
                            return Task::batch([
                                self.load_roles(id),
                                self.load_console_members(id),
                            ]);
                        }
                    }
                    ConsoleTab::Channels => {
                        if let Some(id) = self.server {
                            self.console_loading = true;
                            return self.load_channels(id);
                        }
                    }
                }
            }
            Ui::ChannelKind(kind) => self.channel_kind = kind.to_owned(),
            Ui::InviteFriendChoice(username) => {
                self.invite_friend_username = username;
            }
            Ui::RoleColorPick => {
                return iced::widget::text_input::focus(iced::widget::text_input::Id::new(
                    "role-color",
                ));
            }
            Ui::RoleColorCycle => {
                const PRESETS: [&str; 7] = [
                    "#99aab5", "#ff6b6b", "#ffa94d", "#ffd43b", "#69db7c", "#4dabf7", "#b197fc",
                ];
                let current = self.role_color.to_ascii_lowercase();
                let next = PRESETS
                    .iter()
                    .position(|color| *color == current)
                    .map_or(PRESETS[0], |index| PRESETS[(index + 1) % PRESETS.len()]);
                self.role_color = next.to_owned();
            }
            Ui::ChannelContext {
                server,
                channel,
                name,
                voice,
                can_delete,
            } => {
                if !can_delete {
                    self.status = self
                        .language
                        .get("Only the server owner or an administrator can delete channels")
                        .into();
                } else {
                    self.dialogs.push(Dialog::DeleteChannelConfirm {
                        server,
                        channel,
                        name,
                        voice,
                        console: false,
                    });
                }
            }
            Ui::PromptInput(value) => {
                if let Some(Dialog::Prompt(prompt)) = self.dialogs.last_mut() {
                    let limit = prompt_max_length(&prompt.action);
                    prompt.value = value.chars().take(limit).collect();
                }
            }
            Ui::PromptSubmit => return self.prompt_submit(),
            Ui::CopyMessage(id) => {
                if let Some(item) = self.messages.iter().find(|item| item.wire.id == id) {
                    let body = item.display_text(self.language);
                    if matches!(self.dialogs.last(), Some(Dialog::MessageActions(_))) {
                        self.dialogs.pop();
                    }
                    self.status = self.language.get("Copied").into();
                    return iced::clipboard::write(body);
                }
            }
            Ui::ReplyFromMessage(id) => {
                if let Some(item) = self.messages.iter().find(|item| item.wire.id == id) {
                    self.reply = Some(Reply {
                        id: item.wire.id,
                        author: item.wire.sender.username.clone(),
                        text: item.display_text(self.language).chars().take(240).collect(),
                    });
                    if matches!(self.dialogs.last(), Some(Dialog::MessageActions(_))) {
                        self.dialogs.pop();
                    }
                }
            }
            Ui::RolePerm(permission) => {
                set_role_permission(&mut self.role_permissions, permission);
            }
            Ui::OpenRoleEditor(role_id) => {
                if let Some(role) =
                    role_id.and_then(|id| self.roles.iter().find(|role| role.id == id))
                {
                    self.role_edit_id = Some(role.id);
                    self.role_name = role.name.clone();
                    self.role_color = role.color.clone().unwrap_or_default();
                    self.role_rank = role.rank.to_string();
                    self.role_permissions = role.permissions;
                } else {
                    self.role_edit_id = None;
                    self.role_name.clear();
                    self.role_color.clear();
                    self.role_rank = "1".into();
                    self.role_permissions = ServerPermissions::default();
                }
                self.dialogs.push(Dialog::RoleEditor(role_id));
            }
            Ui::SaveRole => {
                let count = self.role_name.trim().chars().count();
                if !(1..=32).contains(&count) {
                    self.status = self.language.get("Role name: 1–32 characters").into();
                    return Task::none();
                }
                let color = self.role_color.trim();
                if !color.is_empty()
                    && (color.len() != 7
                        || !color.starts_with('#')
                        || !color[1..].bytes().all(|b| b.is_ascii_hexdigit()))
                {
                    self.status = self.language.get("Color must be #RRGGBB or empty").into();
                    return Task::none();
                }
                match self.role_rank.trim().parse::<i64>() {
                    Ok(rank) if (0..=99).contains(&rank) => {}
                    _ => {
                        self.status = self.language.get("Rank must be between 0 and 99").into();
                        return Task::none();
                    }
                }
                if matches!(self.dialogs.last(), Some(Dialog::RoleEditor(_))) {
                    self.dialogs.pop();
                }
                if let Some(server) = self.server {
                    let role_id = self.role_edit_id;
                    return self.action(Action::SaveRole(server, role_id));
                }
            }
            Ui::SaveAdmin => {
                let parsed = (|| -> Option<AdminSettings> {
                    let message_limit = self.adm_message_limit.trim().parse::<i64>().ok()?;
                    let history_limit = self.adm_history_limit.trim().parse::<i64>().ok()?;
                    let text_channels_limit = self.adm_text_channels.trim().parse::<i64>().ok()?;
                    let voice_channels_limit =
                        self.adm_voice_channels.trim().parse::<i64>().ok()?;
                    let voice_room_limit = self.adm_voice_limit.trim().parse::<i64>().ok()?;
                    let group_limit = self.adm_group_limit.trim().parse::<i64>().ok()?;
                    let voice_message_limit =
                        self.adm_voice_msg_limit.trim().parse::<i64>().ok()?;
                    ((50..=100_000).contains(&message_limit)
                        && (0..=100_000).contains(&history_limit)
                        && (1..=100).contains(&text_channels_limit)
                        && (1..=100).contains(&voice_channels_limit)
                        && (2..=200).contains(&voice_room_limit)
                        && (2..=500).contains(&group_limit)
                        && (0..=100).contains(&voice_message_limit))
                    .then(|| AdminSettings {
                        message_limit,
                        history_limit,
                        weekly_clean: self.adm_weekly,
                        auto_update: self.adm_auto_update,
                        text_channels_limit,
                        voice_channels_limit,
                        voice_room_limit,
                        group_limit,
                        voice_message_limit,
                        media_transport: if self.adm_webrtc {
                            "webrtc"
                        } else {
                            "websocket"
                        }
                        .into(),
                    })
                })();
                let Some(settings) = parsed else {
                    self.admin_status = self.language.get("Invalid limit values").into();
                    return Task::none();
                };
                return self.action(Action::SaveAdmin(settings));
            }
            Ui::AdminLoaded(gen, result) if gen == self.generation => match result {
                Ok(settings) => {
                    self.admin_loaded = true;
                    self.adm_message_limit = settings.message_limit.to_string();
                    self.adm_history_limit = settings.history_limit.to_string();
                    self.adm_text_channels = settings.text_channels_limit.to_string();
                    self.adm_voice_channels = settings.voice_channels_limit.to_string();
                    self.adm_voice_limit = settings.voice_room_limit.to_string();
                    self.adm_group_limit = settings.group_limit.to_string();
                    self.adm_voice_msg_limit = settings.voice_message_limit.to_string();
                    self.adm_weekly = settings.weekly_clean;
                    self.adm_auto_update = settings.auto_update;
                    self.adm_webrtc = settings.media_transport == "webrtc";
                }
                Err(e) => self.admin_status = e,
            },
            Ui::AdminSaved(gen, result) if gen == self.generation => match result {
                Ok(()) => {
                    self.admin_status = self.language.get("Limits saved").into();
                    self.status = self.language.get("Limits saved").into();
                    return Task::batch([self.get_config(), self.directory()]);
                }
                Err(e) => self.admin_status = e,
            },
            Ui::ConsoleMembers(gen, id, result)
                if gen == self.generation && self.server == Some(id) =>
            {
                self.console_loading = false;
                match result {
                    Ok(members) => {
                        self.console_members = members;
                        self.console_loaded = Some(id);
                        self.console_error.clear();
                        self.console_status.clear();
                    }
                    Err(e) => {
                        if matches!(self.dialogs.last(), Some(Dialog::ServerConsole(_))) {
                            self.console_error = e;
                        } else {
                            self.status = e;
                        }
                    }
                }
            }
            Ui::StatsLoaded(result) => {
                if let Ok(stats) = result {
                    self.stats = Some(stats);
                }
            }
            Ui::SaveDonation(url) => {
                if matches!(self.dialogs.last(), Some(Dialog::ConfigurePayment)) {
                    self.dialogs.pop();
                }
                self.donation_url = url.clone();
                return self.action(Action::DonationSave(url));
            }
            Ui::BlockDm(peer) => {
                if let Some(online) = &self.online {
                    let api = online.api.clone();
                    let gen = self.generation;
                    return Task::perform(
                        async move {
                            api.get::<Profile>(&format!("/users/{peer}/profile"))
                                .await
                                .map_err(error)
                        },
                        move |result| Ui::BlockDmLoaded(gen, peer, result),
                    );
                }
            }
            Ui::BlockDmLoaded(gen, peer, result) if gen == self.generation => match result {
                Ok(profile) => {
                    if profile.blocked_by_me {
                        self.blocked_peers.insert(peer);
                        self.dialogs
                            .push(Dialog::Confirm(Action::BlockUser(peer, false)));
                    } else {
                        self.blocked_peers.remove(&peer);
                        self.dialogs
                            .push(Dialog::Confirm(Action::BlockUser(peer, true)));
                    }
                }
                Err(e) => {
                    self.status_error = true;
                    self.status = e;
                }
            },
            Ui::Capture(source) => return self.capture(source),
            Ui::CaptureReady(gen, sequence, source, result) if gen == self.generation => {
                let error_text = result
                    .as_ref()
                    .err()
                    .map(|error| self.capture_error_text(source, error));
                let mut ended = None;
                let mut finish = false;
                if let Some(call) = &mut self.call {
                    if call.pending_captures.contains(&source) {
                        call.pending_captures.remove(&source);
                        match result {
                            Ok((handle, receiver)) => {
                                let handle = handle.lock().ok().and_then(|mut slot| slot.take());
                                ended = receiver.lock().ok().and_then(|mut slot| slot.take());
                                if let Some(handle) = handle {
                                    let old = call.captures.insert(source, (sequence, handle));
                                    drop(old);
                                    if source == video::Source::Screen {
                                        self.controls.screen_audio.store(true, Ordering::Relaxed);
                                        call.screen_status.clear();
                                    }
                                    finish = true;
                                }
                            }
                            Err(_) => {
                                let text = error_text.unwrap_or_default();
                                if source == video::Source::Screen {
                                    call.screen_status = text;
                                } else {
                                    self.message_status = text;
                                }
                            }
                        }
                    }
                }
                if finish {
                    self.broadcast_media_state();
                    if let Some(ended) = ended {
                        return Task::perform(ended, move |value| {
                            value.map_or(Ui::Noop, |source| Ui::CaptureEnded(sequence, source))
                        });
                    }
                }
            }
            Ui::MonitorsLoaded(gen, monitors) if gen == self.generation => {
                if matches!(self.dialogs.last(), Some(Dialog::ScreenPicker)) {
                    self.screen_monitors = monitors;
                }
            }
            Ui::CaptureEnded(sequence, source) => {
                let own = self.mine();
                let mut ended = false;
                if let Some(call) = &mut self.call {
                    if call
                        .captures
                        .get(&source)
                        .is_some_and(|(current, _)| *current == sequence)
                    {
                        call.captures.remove(&source);
                        call.pending_captures.remove(&source);
                        ended = true;
                    }
                    if ended {
                        if let Some(user) = own {
                            let key = (user, source.wire_kind());
                            call.video.remove(&key);
                            call.zoom.remove(&key);
                        }
                        if source == video::Source::Screen
                            && !call.captures.contains_key(&video::Source::Screen)
                        {
                            self.controls.screen_audio.store(false, Ordering::Relaxed);
                        }
                    }
                }
                if ended {
                    let text = match source {
                        video::Source::Camera => self
                            .language
                            .get("Camera capture ended or permission was denied"),
                        video::Source::Screen => self
                            .language
                            .get("Screen sharing ended or permission was denied"),
                    }
                    .to_owned();
                    if source == video::Source::Screen {
                        if let Some(call) = &mut self.call {
                            call.screen_status = text;
                        }
                    } else {
                        self.message_status = text;
                    }
                    self.broadcast_media_state();
                }
            }
            Ui::ExpireVideo => {
                let own = self.mine().unwrap_or(0);
                if let Some(call) = &mut self.call {
                    call.video
                        .retain(|_, (time, _)| time.elapsed() < Duration::from_secs(3));
                    call.zoom
                        .retain(|key| call.video.contains_key(key) || key.0 == own);
                    if call
                        .hover_tile
                        .is_some_and(|tile| !call.video.contains_key(&tile) && tile.0 != own)
                    {
                        call.hover_tile = None;
                    }
                }
            }
            Ui::Zoom(key) => {
                if let Some(call) = &mut self.call {
                    if !call.zoom.remove(&key) {
                        call.zoom.insert(key);
                    }
                }
            }
            Ui::Relay(gen, media, notice)
                if gen == self.generation && media == self.media_generation =>
            {
                return self.media_notice(notice)
            }
            Ui::Rejoin(gen, media)
                if gen == self.generation && media == self.media_generation && self.connected =>
            {
                if let Some(call) = &self.call {
                    self.join(call.room);
                }
            }
            Ui::RetryMedia => {
                let room = self.call.as_mut().and_then(|call| {
                    if call.phase == CallPhase::Active {
                        call.media_failed = false;
                        call.attempts = 0;
                        call.ready = false;
                        Some(call.room)
                    } else {
                        None
                    }
                });
                if let Some(room) = room {
                    if self.connected {
                        self.join(room);
                    }
                }
            }
            Ui::Tick => return self.tick(),
            Ui::WatchdogTick => return self.watch_node(),
            Ui::DeleteAccount => return self.delete_account(),
            Ui::PatchNotes => return self.load_patch_notes(),
            Ui::PatchNotesLoaded(gen, result) if gen == self.generation => {
                self.patch_loading = false;
                match result {
                    Ok(notes) => {
                        self.patch_notes = notes;
                        self.patch_notes_loaded = true;
                    }
                    Err(e) => self.patch_error = e,
                }
            }
            Ui::PublicServers => return self.load_public_servers(),
            Ui::PublicServersLoaded(gen, result) if gen == self.generation => {
                self.public_loading = false;
                match result {
                    Ok(servers) => self.public_servers = servers,
                    Err(e) => self.public_error = e,
                }
            }
            Ui::Donation => return self.load_donation(),
            Ui::DonationLoaded(gen, result) if gen == self.generation => {
                self.donation_loading = false;
                match result {
                    Ok(info) => {
                        self.donation_url = info.url.clone();
                        self.donation = Some(info);
                    }
                    Err(e) => self.donation_error = e,
                }
            }
            Ui::BadgeRequests => return self.load_badge_requests(),
            Ui::BadgeRequestsLoaded(gen, result) if gen == self.generation => {
                self.badge_loading = false;
                match result {
                    Ok(items) => self.badge_requests = items,
                    Err(e) => self.badge_error = e,
                }
            }
            Ui::InviteCreated(gen, _server, result) if gen == self.generation => match result {
                Ok(invite) => {
                    if let Some(online) = &self.online {
                        let mut link = online.api.origin().to_owned();
                        link.push_str("/?invite=");
                        link.push_str(&invite.code);
                        self.dialogs.push(Dialog::InviteLink(link));
                    }
                }
                Err(e) => self.status = e,
            },
            Ui::PreviewLoaded(code, result) => {
                if let Ok(preview) = result {
                    self.invite_previews.insert(code, preview);
                }
            }
            Ui::ReactionsLoaded(gen, room, message_id, result) if gen == self.generation => {
                if self.room() == Some(room) {
                    match result {
                        Ok(reactions) => {
                            if let Some(item) = self
                                .messages
                                .iter_mut()
                                .find(|item| item.wire.id == message_id)
                            {
                                item.wire.reactions = reactions;
                            }
                        }
                        Err(e) => self.status = e,
                    }
                }
            }
            Ui::Roles(gen, server, result)
                if gen == self.generation && self.server == Some(server) =>
            {
                self.console_loading = false;
                match result {
                    Ok(roles) => {
                        self.roles = roles;
                        self.console_error.clear();
                        self.console_status.clear();
                    }
                    Err(e) => {
                        if matches!(self.dialogs.last(), Some(Dialog::ServerConsole(_))) {
                            self.console_error = e;
                        } else {
                            self.status = e;
                        }
                    }
                }
            }
            Ui::WorkshopInfoLoaded(gen, result) if gen == self.generation => match result {
                Ok(info) => self.android_update = Some(info),
                Err(_) => self.android_update = None,
            },
            Ui::Copy(text) => {
                self.status = self.language.get("Link copied").into();
                return iced::clipboard::write(text);
            }
            _ => {}
        }
        Task::none()
    }

    fn open_dialog(&mut self, mut dialog: Dialog) -> Task<Ui> {
        self.controls.ptt_held.store(false, Ordering::Relaxed);
        match &mut dialog {
            Dialog::DeleteAccount => {
                self.delete_password = Zeroizing::default();
                self.delete_totp = Zeroizing::default();
            }
            Dialog::AddServer => self.server_url.clear(),
            Dialog::Prompt(prompt) => match &prompt.action {
                PromptAction::RenameServer(server) => {
                    if let Some(server) = self.lists.servers.iter().find(|item| item.id == *server)
                    {
                        prompt.value = server.name.clone();
                    }
                }
                _ => {}
            },
            Dialog::ScreenPicker => {
                self.screen_monitors.clear();
                let gen = self.generation;
                let _ = &mut dialog;
                self.dialogs.push(dialog);
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(belka_media::video::list_monitors)
                            .await
                            .unwrap_or_default()
                    },
                    move |monitors| Ui::MonitorsLoaded(gen, monitors),
                );
            }
            Dialog::MediaSettings => {
                self.audio_outputs = belka_media::output_devices();
                self.audio_inputs = belka_media::input_devices();
                self.media_status.clear();
                let gen = self.generation;
                let _ = &mut dialog;
                self.dialogs.push(dialog);
                return Task::perform(
                    async move { belka_media::video::list_cameras() },
                    move |devices| Ui::CameraDevices(gen, devices),
                );
            }
            Dialog::InviteFriend { .. } => {
                self.invite_friend_username = self
                    .lists
                    .friends
                    .first()
                    .map(|friend| friend.username.clone())
                    .unwrap_or_default();
            }
            Dialog::JoinInvite { .. } => {}
            _ => {}
        }
        self.dialogs.push(dialog);
        match self.dialogs.last() {
            Some(Dialog::PatchNotes) => {
                self.patch_version.clear();
                self.patch_title.clear();
                self.patch_body.clear();
                self.patch_editor = iced::widget::text_editor::Content::new();
                self.patch_edit_id = None;
                self.patch_edit_body.clear();
                self.patch_loading = true;
                self.patch_error.clear();
                self.patch_notes_loaded = false;
                return self.load_patch_notes();
            }
            Some(Dialog::PublicServers) => {
                self.public_loading = true;
                self.public_error.clear();
                return self.load_public_servers();
            }
            Some(Dialog::Donation) => {
                self.donation_loading = true;
                self.donation_error.clear();
                return self.load_donation();
            }
            Some(Dialog::ConfigurePayment) => {
                self.donation_url = self.effective_donation_url();
                return self.load_donation();
            }
            Some(Dialog::BadgeRequests) => {
                self.badge_loading = true;
                self.badge_error.clear();
                return self.load_badge_requests();
            }
            Some(Dialog::Workshop) => return self.load_workshop_info(),
            Some(Dialog::ServerConsole(tab)) => {
                self.console_loading = true;
                self.console_error.clear();
                if let Some(server) = self
                    .server
                    .and_then(|id| self.lists.servers.iter().find(|server| server.id == id))
                    .cloned()
                {
                    if matches!(tab, ConsoleTab::Overview) {
                        self.name = server.name.clone();
                    }
                    let id = server.id;
                    return Task::batch([
                        self.load_channels(id),
                        self.load_roles(id),
                        self.load_console_members(id),
                    ]);
                }
                self.dialogs.pop();
            }
            Some(Dialog::RoleEditor(_)) => {}
            Some(Dialog::Prompt(_)) => {
                return iced::widget::text_input::focus(iced::widget::text_input::Id::new(
                    "prompt-input",
                ));
            }
            _ => {}
        }
        Task::none()
    }

    fn prompt_submit(&mut self) -> Task<Ui> {
        let Some(Dialog::Prompt(prompt)) = self.dialogs.last().cloned() else {
            return Task::none();
        };
        let value = prompt.value.trim().to_owned();
        match prompt.action {
            PromptAction::CreateRoom => {
                if value.is_empty() {
                    self.status = self.language.get("Enter a name").into();
                    return Task::none();
                }
                self.dialogs.pop();
                self.name = value;
                self.action(Action::CreateRoom)
            }
            PromptAction::CreateServer => {
                let count = value.chars().count();
                if !(2..=48).contains(&count) {
                    self.status = self.language.get("Server name: 2–48 characters").into();
                    return Task::none();
                }
                self.dialogs.pop();
                self.name = value;
                self.action(Action::CreateServer)
            }
            PromptAction::Dm => {
                let username = value.trim_start_matches('@').to_owned();
                if username.is_empty() {
                    self.status = self.language.get("Enter a username").into();
                    return Task::none();
                }
                self.dialogs.pop();
                self.action(Action::Dm(username))
            }
            PromptAction::JoinInvite => {
                if value.is_empty() {
                    self.status = self.language.get("Enter an invitation link or code").into();
                    return Task::none();
                }
                let code = invite_code_from_input(&value);
                if code.is_empty() {
                    self.status = self.language.get("Enter an invitation link or code").into();
                    return Task::none();
                }
                self.dialogs.pop();
                self.invite = value;
                self.join_preview_pending = true;
                let Some(online) = &self.online else {
                    self.join_preview_pending = false;
                    return Task::none();
                };
                let api = online.api.clone();
                let gen = self.generation;
                let key = code.clone();
                return Task::perform(
                    async move {
                        api.get::<belka_protocol::InvitePreview>(&format!("/invites/{code}"))
                            .await
                            .map_err(error)
                    },
                    move |result| Ui::InvitePreviewForJoin(gen, key.clone(), result),
                );
            }
            PromptAction::RenameServer(server) => {
                self.dialogs.pop();
                self.action(Action::RenameServer(server, value))
            }
            PromptAction::MakeAdmin { user_id, .. } => {
                if value != self.language.admin_confirm_phrase() {
                    self.status = self.language.get("Confirmation text does not match").into();
                    return Task::none();
                }
                self.dialogs.pop();
                self.action(Action::GrantAdmin(user_id, value))
            }
            PromptAction::DeleteUser { user_id, username } => {
                if value != username {
                    self.status = self.language.get("Type the username to confirm").into();
                    return Task::none();
                }
                self.dialogs.pop();
                self.dialogs
                    .push(Dialog::Confirm(Action::AdminDeleteUser(user_id, username)));
                Task::none()
            }
            PromptAction::NewChannel { server } => {
                if value.is_empty() {
                    self.status = self.language.get("Enter a channel name").into();
                    return Task::none();
                }
                self.dialogs.pop();
                self.channel_name = value;
                self.channel_kind = "text".into();
                self.action(Action::CreateChannel(server, "text"))
            }
            PromptAction::CallAdd => {
                if value.is_empty() {
                    self.status = self.language.get("Enter a username").into();
                    return Task::none();
                }
                self.dialogs.pop();
                self.group_user = value;
                self.update(Ui::CallAdd)
            }
            PromptAction::InviteToVoice => {
                if value.is_empty() {
                    self.status = self.language.get("Enter a username").into();
                    return Task::none();
                }
                self.dialogs.pop();
                self.invite = value.clone();
                self.action(Action::InviteToVoice(value))
            }
            PromptAction::DonationProofUrl => {
                if value.is_empty() {
                    return Task::none();
                }
                self.dialogs.pop();
                self.dialogs.push(Dialog::Prompt(PromptState {
                    action: PromptAction::DonationProofName(value),
                    value: String::new(),
                }));
                Task::none()
            }
            PromptAction::DonationProofName(url) => {
                if value.is_empty() {
                    return Task::none();
                }
                self.dialogs.pop();
                self.badge_url = url;
                self.badge_note = value;
                self.action(Action::RequestBadge("sponsor"))
            }
            PromptAction::BadgeArtistUrl => {
                if value.is_empty() {
                    return Task::none();
                }
                self.dialogs.pop();
                self.dialogs.push(Dialog::Prompt(PromptState {
                    action: PromptAction::BadgeArtistNote(value),
                    value: String::new(),
                }));
                Task::none()
            }
            PromptAction::BadgeArtistNote(url) => {
                self.dialogs.pop();
                self.badge_url = url;
                self.badge_note = value;
                self.action(Action::RequestBadge("artist"))
            }
            PromptAction::SelfDeletePassword => {
                if prompt.value.is_empty() {
                    return Task::none();
                }
                self.delete_password = Zeroizing::new(prompt.value.clone());
                self.delete_totp = Zeroizing::default();
                self.dialogs.pop();
                self.dialogs.push(Dialog::Confirm(Action::DeleteAccount));
                Task::none()
            }
            PromptAction::SelfDeleteTotp => {
                if value.len() != 6 || !value.bytes().all(|b| b.is_ascii_digit()) {
                    self.status = self.language.get("Enter your two-factor code").into();
                    return Task::none();
                }
                self.delete_totp = Zeroizing::new(value);
                self.dialogs.pop();
                self.account_deleting = true;
                self.action(Action::DeleteAccount)
            }
        }
    }

    fn restart_media(&mut self) {
        if let Some(call) = &self.call {
            if call.phase == CallPhase::Active {
                let room = call.room;
                self.stop_media = None;
                self.stop_rtc();
                self.media_generation = self.media_generation.wrapping_add(1);
                self.join(room);
            }
        }
    }

    fn load_admin_settings(&self) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        let api = online.api.clone();
        let gen = self.generation;
        Task::perform(
            async move {
                api.get::<AdminSettings>("/admin/settings")
                    .await
                    .map_err(error)
            },
            move |result| Ui::AdminLoaded(gen, result),
        )
    }

    fn load_console_members(&self, id: i64) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        let api = online.api.clone();
        let gen = self.generation;
        Task::perform(
            async move {
                api.get::<Vec<Member>>(&format!("/servers/{id}/members"))
                    .await
                    .map_err(error)
            },
            move |result| Ui::ConsoleMembers(gen, id, result),
        )
    }

    fn load_profile(&self, id: i64) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        let api = online.api.clone();
        let gen = self.generation;
        let path = match self.server {
            Some(server) => format!("/users/{id}/profile?server={server}"),
            None => format!("/users/{id}/profile"),
        };
        Task::perform(
            async move { api.get(&path).await.map_err(error) },
            move |result| Ui::ProfileLoaded(gen, id, result),
        )
    }

    fn load_reactions(&self, message_id: i64) -> Task<Ui> {
        let (Some(room), Some(online)) = (self.room(), &self.online) else {
            return Task::none();
        };
        let api = online.api.clone();
        let gen = self.generation;
        Task::perform(
            async move {
                api.get::<Vec<belka_protocol::Reaction>>(&format!(
                    "/conversations/{room}/messages/{message_id}/reactions"
                ))
                .await
                .map_err(error)
            },
            move |result| Ui::ReactionsLoaded(gen, room, message_id, result),
        )
    }

    fn load_stats(&self) -> Task<Ui> {
        let Some(prepared) = &self.prepared else {
            return Task::none();
        };
        let api = prepared.api.anonymous();
        Task::perform(
            async move { api.get::<PublicStats>("/stats").await.map_err(error) },
            Ui::StatsLoaded,
        )
    }

    fn set_call_notice(&mut self, key: &'static str) {
        self.call_notice = Some((self.language.get(key).to_owned(), Instant::now()));
        self.status = self.language.get(key).into();
    }

    /// Raw chosen presence preference (online / dnd / invisible).
    pub fn own_raw_status(&self) -> &str {
        self.mine()
            .and_then(|id| self.presence.get(&id))
            .and_then(|presence| presence.raw_status.as_deref())
            .or_else(|| {
                self.lists
                    .profile
                    .as_ref()
                    .map(|profile| profile.presence_status.as_str())
            })
            .filter(|value| !value.is_empty())
            .unwrap_or("online")
    }

    pub fn room(&self) -> Option<i64> {
        self.active.as_ref().map(|a| a.0)
    }

    pub fn session_username(&self) -> Option<String> {
        self.online
            .as_ref()
            .map(|online| online.session.username.clone())
            .filter(|name| !name.is_empty())
    }

    pub fn member_role_pending(&self) -> Option<i64> {
        self.pending_member_role
    }

    pub fn moderation_pending(&self) -> Option<i64> {
        self.pending_moderation
    }

    pub fn is_sending(&self) -> bool {
        self.sending
    }

    pub fn reaction_pending_id(&self) -> Option<i64> {
        self.reaction_pending
    }

    pub fn peer_blocked(&self, user_id: i64) -> bool {
        self.blocked_peers.contains(&user_id)
    }

    pub fn can_record_voice(&self) -> bool {
        self.call.is_none()
            && self.stop_recording.is_none()
            && !self.muted_by_server()
            && self.room().is_some_and(|room| {
                self.conversations
                    .iter()
                    .any(|c| c.id == room && c.kind == "dm")
            })
    }

    fn record_voice(&mut self) -> Task<Ui> {
        if matches!(self.dialogs.last(), Some(Dialog::RecordVoice)) {
            self.dialogs.pop();
        }
        if !self.can_record_voice() {
            return Task::none();
        }
        let (Some(online), Some(room)) = (self.online.clone(), self.room()) else {
            return Task::none();
        };
        let (stop, decision) = oneshot::channel();
        self.stop_recording = Some(stop);
        self.recording_since = Some(Instant::now());
        self.recording_sequence = self.recording_sequence.wrapping_add(1);
        let (gen, sequence) = (self.generation, self.recording_sequence);
        Task::perform(
            async move {
                let Some(note) = belka_media::voice_note::record(decision)
                    .await
                    .map_err(error)?
                else {
                    return Ok(false);
                };
                online
                    .api
                    .send_voice_note(
                        &online.session,
                        online.pins.as_ref(),
                        room,
                        note.seconds,
                        note.ogg,
                    )
                    .await
                    .map_err(error)?;
                Ok(true)
            },
            move |result| Ui::VoiceSent(gen, sequence, room, result),
        )
    }

    fn configure_totp(&mut self, action: TotpAction) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        if self.totp_busy
            || self.password.is_empty()
            || !matches!(self.dialogs.last(), Some(Dialog::Totp { .. }))
        {
            return Task::none();
        }
        self.totp_was_disable = matches!(action, TotpAction::Disable);
        self.totp_status.clear();
        let code = if matches!(action, TotpAction::Prepare) {
            None
        } else {
            if self.totp.len() != 6 || !self.totp.bytes().all(|b| b.is_ascii_digit()) {
                self.totp_status = self.language.get("Enter your two-factor code").into();
                return Task::none();
            }
            Some(std::mem::take(&mut self.totp))
        };
        let name = match action {
            TotpAction::Prepare => "prepare",
            TotpAction::Enable => "enable",
            TotpAction::Disable => "disable",
        };
        self.totp_busy = true;
        self.status.clear();
        let password = self.password.clone();
        let username = online.session.username.clone();
        let api = online.api.clone();
        let gen = self.generation;
        Task::perform(
            async move {
                #[derive(serde::Serialize)]
                struct Request<'a> {
                    action: &'static str,
                    login_secret: &'a str,
                    #[serde(skip_serializing_if = "Option::is_none")]
                    code: Option<&'a str>,
                }
                #[derive(serde::Deserialize)]
                struct Response {
                    secret: Option<String>,
                }
                let secret = tokio::task::spawn_blocking(move || {
                    belka_crypto::login_secret(&username, &password)
                })
                .await
                .map_err(|_| "Could not start authentication".to_owned())?
                .map_err(error)?;
                let response = api
                    .post(
                        "/me/totp",
                        &Request {
                            action: name,
                            login_secret: &secret,
                            code: code.as_deref().map(String::as_str),
                        },
                    )
                    .await
                    .map_err(error)?
                    .json::<Response>()
                    .await
                    .map_err(error)?;
                Ok(response.secret.map(Zeroizing::new))
            },
            move |result| Ui::TotpConfigured(gen, result),
        )
    }

    pub fn effective_donation_url(&self) -> String {
        let Some(info) = &self.donation else {
            return self.donation_url.clone();
        };
        if !info.url.is_empty() {
            return info.url.clone();
        }
        if let Some(links) = &info.links {
            for key in ["sbp", "card", "eur", "usd"] {
                if let Some(value) = links.get(key).and_then(Value::as_str) {
                    if !value.is_empty() {
                        return value.to_owned();
                    }
                }
            }
        }
        String::new()
    }

    fn maybe_check_admin_updates(&mut self) -> Task<Ui> {
        if self.admin_update_checked || self.admin_update_pending {
            return Task::none();
        }
        if !self
            .lists
            .profile
            .as_ref()
            .is_some_and(|profile| profile.is_admin)
        {
            return Task::none();
        }
        let Some(online) = &self.online else {
            return Task::none();
        };
        self.admin_update_checked = true;
        self.admin_update_pending = true;
        let api = online.api.clone();
        let gen = self.generation;
        Task::perform(
            async move {
                api.get::<UpdateCheck>("/admin/update-check")
                    .await
                    .map_err(error)
            },
            move |result| Ui::AdminUpdateBanner(gen, result),
        )
    }

    pub fn sort_conversations(&mut self) {
        self.conversations.sort_by(|a, b| {
            let ka = *self.conversation_activity.get(&a.id).unwrap_or(&0) as i64;
            let kb = *self.conversation_activity.get(&b.id).unwrap_or(&0) as i64;
            kb.max(b.updated_at).cmp(&ka.max(a.updated_at))
        });
    }

    fn save(&self) {
        if let Some(store) = &self.store {
            store.save(&self.settings);
        }
    }

    pub fn switch_blocked(&self) -> bool {
        self.call.is_some() || !self.lists.calls.is_empty()
    }

    fn disallow_restoration(&self) {
        if let Some(store) = &self.store {
            store.allow_restoration(self.settings.network, &self.settings.endpoint, false);
        }
    }

    pub fn instance_name(&self, network: Network, endpoint: &str) -> Option<&str> {
        let endpoint = Api::parse_origin(endpoint, network).ok()?;
        self.instances
            .iter()
            .find(|(net, item)| *net == network && item.url == endpoint.as_str())
            .map(|(_, item)| item.name.as_str())
    }

    pub fn connection_ready(&self) -> bool {
        self.prepared.is_some()
    }

    pub fn transport_origin(&self) -> Option<&str> {
        self.prepared.as_ref().map(|prepared| prepared.api.origin())
    }

    fn open_picker(&mut self) -> Task<Ui> {
        if self.busy || matches!(self.startup, Startup::Preparing(..) | Startup::Restoring) {
            return Task::none();
        }
        self.picker = Some(self.target.clone().unwrap_or_else(|| self.settings.clone()));
        self.update(Ui::Discover)
    }

    fn add_server(&mut self, network: Network) -> Task<Ui> {
        let raw = self.server_url.trim().to_owned();
        let Ok(url) = Api::parse_origin(&raw, network) else {
            self.status = self
                .language
                .get("An address like https://… is needed")
                .into();
            return Task::none();
        };
        let name = url
            .host_str()
            .map(|host| host.trim_matches(['[', ']']).to_owned())
            .filter(|host| !host.is_empty())
            .unwrap_or_else(|| url.to_string());
        if let Some(store) = &self.store {
            let mut custom = store.instance_list("custom");
            let entries = match network {
                Network::Clear => &mut custom.clearnet,
                Network::Ygg => &mut custom.ygg,
            };
            entries.retain(|item| item.url != url.as_str());
            entries.insert(
                0,
                Instance {
                    name: name.chars().take(100).collect(),
                    url: url.to_string(),
                },
            );
            entries.truncate(200);
            store.save_instance_list("custom", &custom);
        }
        self.dialogs.clear();
        self.server_url.clear();
        let (current_network, origin) = self.prepared.as_ref().map_or(
            (self.settings.network, self.settings.endpoint.clone()),
            |p| (p.api.network(), p.api.origin().to_owned()),
        );
        self.instances =
            connection::instances(self.store.as_deref(), current_network, &origin, &[]);
        let mut target = self.picker.clone().unwrap_or_else(|| self.settings.clone());
        target.network = network;
        target.endpoint = url.to_string();
        target.ca.clear();
        target.ca_sha256 = None;
        target.proxy.clear();
        self.apply_route(target)
    }

    fn apply_route(&mut self, mut target: Settings) -> Task<Ui> {
        let Ok(url) = Api::parse_origin(&target.endpoint, target.network) else {
            self.status = self
                .language
                .get("An address like https://… is needed")
                .into();
            return Task::none();
        };
        target.endpoint = url.to_string();
        target.ca.clear();
        target.ca_sha256 = None;
        target.proxy.clear();
        target.remember = true;
        self.open_picker_after_prepare = false;
        self.prepare(target, false)
    }

    fn prepare(&mut self, target: Settings, automatic: bool) -> Task<Ui> {
        self.reset();
        self.username.clear();
        self.picker = None;
        self.discovery_generation = self.discovery_generation.wrapping_add(1);
        self.discovering = false;
        if target.network != Network::Ygg {
            self.prepared = None;
        }
        self.target = Some(target.clone());
        self.startup = Startup::Preparing("Checking the instance…");
        let gen = self.generation;
        let (tx, rx) = mpsc::channel(24);
        let node = self.prepared.as_ref().and_then(|p| p.node.clone());
        let fallback = if automatic {
            let (network, endpoint) = match target.network {
                Network::Clear => {
                    let network = Network::Ygg;
                    let endpoint = target
                        .last_good(network)
                        .unwrap_or_else(|| connection::default_endpoint(network));
                    (network, Some(endpoint.to_owned()))
                }
                Network::Ygg => {
                    let network = Network::Ygg;
                    let endpoint = self
                        .instances
                        .iter()
                        .find(|(net, item)| {
                            *net == network
                                && item.url.trim_end_matches('/')
                                    != target.endpoint.trim_end_matches('/')
                        })
                        .map(|(_, item)| item.url.clone());
                    (network, endpoint)
                }
            };
            endpoint.map(|endpoint| (network, endpoint))
        } else {
            None
        };
        let failed_target = target.clone();
        let task = Task::perform(
            async move {
                let mut target = target;
                target.ca.clear();
                target.ca_sha256 = None;
                target.proxy.clear();
                target.remember = true;
                let progress = |message, _attempt| {
                    let _ = tx.try_send(Ui::ConnectionProgress(gen, message));
                };
                let result = connection::prepare(&target, node.clone(), progress).await;
                if result.as_ref().is_err_and(|e| ygg::is_unreachable(e)) {
                    if let Some((network, endpoint)) = fallback {
                        let _ = tx.try_send(Ui::ConnectionFallback(gen, network, endpoint.clone()));
                        target.network = network;
                        target.endpoint = endpoint;
                        target.remember = true;
                        target.proxy.clear();
                        target.ca.clear();
                        target.ca_sha256 = None;
                        let result = connection::prepare(&target, node, progress).await;
                        return Some((target, result));
                    }
                }
                Some((target, result))
            },
            move |result| match result {
                Some((target, result)) => Ui::Prepared(gen, target, result),
                None => Ui::Prepared(
                    gen,
                    failed_target.clone(),
                    Err("Could not load connection settings"),
                ),
            },
        );
        let progress = Task::run(receiver_stream(rx), |message| message);
        let (task, handle) = Task::batch([task, progress]).abortable();
        self.connection_task = Some(handle.abort_on_drop());
        task
    }

    fn finish_preparation(
        &mut self,
        target: Settings,
        result: Result<Prepared, &'static str>,
    ) -> Task<Ui> {
        let open_picker = std::mem::take(&mut self.open_picker_after_prepare);
        let prepared = match result {
            Ok(prepared) => prepared,
            Err(error) => {
                self.target = Some(target);
                self.startup = Startup::Failed(error);
                return Task::none();
            }
        };
        self.target = None;
        self.settings.network = target.network;
        self.settings.endpoint = prepared.api.origin().to_owned();
        self.settings.ca = PathBuf::new();
        self.settings.ca_sha256 = None;
        self.settings.proxy.clear();
        self.settings.remember = true;
        self.settings.record_good();
        self.save();
        self.instances = connection::instances(
            self.store.as_deref(),
            self.settings.network,
            prepared.api.origin(),
            &[],
        );
        let api = prepared.api.clone();
        self.prepared = Some(prepared);
        if open_picker && self.online.is_none() {
            self.startup = Startup::Ready;
            self.busy = false;
            let mut picker = self.settings.clone();
            picker.ca.clear();
            picker.ca_sha256 = None;
            picker.proxy.clear();
            self.picker = Some(picker);
            let discover = self.update(Ui::Discover);
            return Task::batch([discover, self.load_stats()]);
        }
        self.startup = Startup::Restoring;
        self.watchdog_due = Instant::now() + Duration::from_secs(30);
        let gen = self.generation;
        let network = self.settings.network;
        let store = self.store.clone();
        let restore = Task::perform(
            async move {
                let store = store?;
                let origin = api.origin().to_owned();
                if !store.restoration_allowed(network, &origin) {
                    return None;
                }
                let saved = tokio::time::timeout(
                    Duration::from_secs(5),
                    tokio::task::spawn_blocking(move || store::device_session(network, &origin)),
                )
                .await
                .ok()?
                .ok()??;
                let pins = Arc::new(InstancePins::new(store, network, api.origin()));
                let (api, session) =
                    tokio::time::timeout(Duration::from_secs(5), api.resume_device(&saved))
                        .await
                        .ok()?
                        .ok()?;
                Some(Arc::new(Online {
                    api,
                    session,
                    pins,
                    saved: true,
                }))
            },
            move |online| Ui::Restored(gen, online),
        );
        let stats = self.load_stats();
        let (task, handle) = restore.abortable();
        self.connection_task = Some(handle.abort_on_drop());
        Task::batch([task, stats])
    }

    fn authenticate(&mut self, register: bool) -> Task<Ui> {
        if self.busy
            || self.online.is_some()
            || self.picker.is_some()
            || !matches!(self.startup, Startup::Ready)
            || self.username.trim().is_empty()
            || self.password.is_empty()
        {
            return Task::none();
        }
        let Some(prepared) = &self.prepared else {
            return Task::none();
        };
        let api = prepared.api.anonymous();
        let Some(store) = self.store.clone() else {
            self.status = self
                .language
                .get("Could not open the identity pin database")
                .into();
            return Task::none();
        };
        self.busy = true;
        self.watchdog_pending = false;
        self.status.clear();
        self.generation = self.generation.wrapping_add(1);
        self.save();
        let generation = self.generation;
        let settings = self.settings.clone();
        let name = self.username.trim().to_owned();
        let password = std::mem::take(&mut self.password);
        let totp = std::mem::take(&mut self.totp);
        let bootstrap = std::mem::take(&mut self.bootstrap_code);
        Task::perform(
            async move {
                let pins = Arc::new(InstancePins::new(store, settings.network, api.origin()));
                if settings.remember && !register && totp.is_empty() {
                    if let Some((api, session)) =
                        resume_saved(&api, settings.network, &name, &password).await
                    {
                        return Ok(Arc::new(Online {
                            api,
                            session,
                            pins,
                            saved: true,
                        }));
                    }
                }
                let (api, session, mut record) = api
                    .authenticate(name, password.clone(), register, totp, bootstrap)
                    .await
                    .map_err(|e| {
                        if matches!(e, belka_api::Error::Totp) {
                            AuthFailure::Totp(password)
                        } else if let belka_api::Error::BootstrapRequired(message) = e {
                            AuthFailure::Bootstrap(message)
                        } else {
                            AuthFailure::Other(e.to_string())
                        }
                    })?;
                let saved = if settings.remember && record.enable_device_restore(&session).is_ok() {
                    let origin = api.origin().to_owned();
                    tokio::task::spawn_blocking(move || {
                        store::store_device_session(settings.network, &origin, &record).is_some()
                    })
                    .await
                    .unwrap_or(false)
                } else {
                    false
                };
                Ok(Arc::new(Online {
                    api,
                    session,
                    pins,
                    saved,
                }))
            },
            move |result| Ui::Authenticated(generation, result),
        )
    }

    fn authenticated(&mut self, result: Result<Arc<Online>, AuthFailure>) -> Task<Ui> {
        self.busy = false;
        self.totp_busy = false;
        let online = match result {
            Ok(online) => online,
            Err(AuthFailure::Totp(password)) => {
                self.needs_totp = true;
                self.password = password;
                return iced::widget::text_input::focus(iced::widget::text_input::Id::new(
                    "login-totp",
                ));
            }
            Err(AuthFailure::Bootstrap(message)) => {
                self.needs_bootstrap = true;
                self.status = message;
                return iced::widget::text_input::focus(iced::widget::text_input::Id::new(
                    "login-bootstrap",
                ));
            }
            Err(AuthFailure::Other(message)) => {
                self.status = message;
                return Task::none();
            }
        };
        self.needs_totp = false;
        self.needs_bootstrap = false;
        self.bootstrap_code = Zeroizing::default();
        self.settings.endpoint = online.api.origin().to_owned();
        if let Some(store) = &self.store {
            store.allow_restoration(self.settings.network, online.api.origin(), online.saved);
        }
        self.save();
        self.panel = Panel::Chat;
        if self.settings.remember && !online.saved {
            self.status = self
                .language
                .get("Could not save your session locally")
                .into();
        }
        self.online = Some(online.clone());
        let control = self.start_control(online.api.clone());
        let config = self.get_config();
        Task::batch([
            control,
            config,
            self.refresh(),
            self.directory(),
            self.mute_time(),
        ])
    }

    fn start_control(&mut self, api: Api) -> Task<Ui> {
        let gen = self.generation;
        self.recovery_task.take();
        self.watchdog_pending = false;
        self.alternate_pending = false;
        self.alternate_task.take();
        if let Some(task) = self.control_task.take() { task.abort(); }
        self.watchdog_due = Instant::now() + Duration::from_secs(30);
        self.socket_generation = self.socket_generation.wrapping_add(1);
        let socket = self.socket_generation;
        let (commands, rx) = mpsc::unbounded_channel();
        let (updates, events) = mpsc::channel(64);
        self.ctl = Some(commands);
        self.control_task = Some(tokio::spawn(belka_api::control(api, rx, updates)));
        Task::run(receiver_stream(events), move |event| {
            Ui::Ws(gen, socket, Arc::new(event))
        })
    }

    fn reset(&mut self) {
        self.connection_task.take();
        self.recovery_task.take();
        self.alternate_task.take();
        if let Some(task) = self.control_task.take() { task.abort(); }
        self.watchdog_pending = false;
        self.watchdog_failures = 0;
        self.picker = None;
        self.target = None;
        self.generation = self.generation.wrapping_add(1);
        self.ctl = None;
        self.alternate_pending = false;
        self.last_alternate = None;
        self.online = None;
        self.connected = false;
        self.busy = false;
        self.totp_busy = false;
        self.needs_totp = false;
        self.needs_bootstrap = false;
        self.bootstrap_code = Zeroizing::default();
        self.password = Zeroizing::default();
        self.totp = Zeroizing::default();
        self.stop_call();
        self.clear_chat();
        self.drafts.clear();
        self.message_retries.clear();
        self.panel = Panel::Chat;
        self.conversations.clear();
        self.conversation_activity.clear();
        self.search_generation = self.search_generation.wrapping_add(1);
        self.search_loading = false;
        self.found_query.clear();
        self.refresh_search_on_finish = false;
        self.server = None;
        self.channels.clear();
        self.lists = Arc::default();
        self.presence.clear();
        self.found.clear();
        self.search.clear();
        self.nickname.clear();
        self.name.clear();
        self.invite.clear();
        self.invite_friend_username.clear();
        self.group_user.clear();
        self.show_profile = None;
        self.profile_requested = None;
        self.dialogs.clear();
        self.call_notice = None;
        self.console_members.clear();
        self.console_loaded = None;
        self.admin_loaded = false;
        self.admin_status.clear();
        self.key_peers.clear();
        self.key_rows.clear();
        self.camera_devices.clear();
        self.patch_edit_id = None;
        self.patch_edit_body.clear();
        self.patch_loading = false;
        self.patch_error.clear();
        self.public_loading = false;
        self.public_error.clear();
        self.badge_loading = false;
        self.badge_error.clear();
        self.donation_loading = false;
        self.donation_error.clear();
        self.console_loading = false;
        self.console_error.clear();
        self.patch_notes_loaded = false;
        self.admin_update_notice = None;
        self.admin_update_checked = false;
        self.admin_update_pending = false;
        self.pending_join_server = false;
        self.pending_auto_open_channel = false;
        self.pending_presence = None;
        self.presence_previous = None;
        self.pending_profile_delete = None;
        self.profile_action_pending = false;
        self.badge_review_pending = None;
        self.dm_policy_dirty = false;
        self.bio_dirty = false;
        self.totp_status.clear();
        self.totp_was_disable = false;
        self.join_preview_pending = false;
        self.message_status.clear();
        self.media_status.clear();
        self.screen_monitors.clear();
        self.uploading = false;
        self.pending_upload_path = None;
        self.history_reset_at = None;
        self.role_edit_id = None;
        self.role_permissions = ServerPermissions::default();
        self.channel_name.clear();
        self.channel_kind = "text".into();
        self.role_rank.clear();
        self.message_limit = 500;
        self.rtc_config = RtcConfig::default();
        self.status.clear();
        self.status_error = false;
        self.toasts.clear();
        self.settings_status.clear();
        self.settings_status_at = None;
        self.pending_profile_save = false;
        self.pending_admin_action = false;
        self.console_loading = false;
        self.console_error.clear();
        self.console_status.clear();
        self.pending_channel_create = false;
        self.pending_member_role = None;
        self.pending_moderation = None;
        self.status_seen.clear();
        self.check = None;
        self.mute_until = None;
        self.sending = false;
        self.account_deleting = false;
        self.cleanup_pending = false;
        self.reaction_pending = None;
        self.pending_success = None;
        self.swap_guard = None;
        self.last_send = None;
        self.last_notice = None;
        self.last_read_mark = None;
        self.available_calls.clear();
        self.available_call_members.clear();
        self.invite_previews.clear();
        self.patch_notes.clear();
        self.public_servers.clear();
        self.badge_requests.clear();
        self.donation = None;
        self.badge_url.clear();
        self.badge_note.clear();
        self.delete_password = Zeroizing::default();
        self.delete_totp = Zeroizing::default();
        self.bio.clear();
        self.dm_policy = "all".into();
        self.watch = None;
        self.roles.clear();
        self.role_name.clear();
        self.role_color.clear();
        self.android_update = None;
    }

    fn refresh(&mut self) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        self.list_revision = self.list_revision.wrapping_add(1);
        let (gen, rev) = (self.generation, self.list_revision);
        let api = online.api.clone();
        Task::perform(
            async move { api.get("/conversations").await.map_err(error) },
            move |r| Ui::Latest(gen, rev, r),
        )
    }

    fn directory(&self) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        let api = online.api.clone();
        let gen = self.generation;
        Task::perform(
            async move {
                let (profile, friends, requests, rooms, servers, calls, active) = tokio::join!(
                    api.get("/me"),
                    api.get("/friends"),
                    api.get("/friends/requests"),
                    api.get("/room-invites"),
                    api.get("/servers"),
                    api.get("/call-invites"),
                    api.get::<Vec<Value>>("/calls"),
                );
                Arc::new(Lists {
                    profile: profile.ok(),
                    friends: friends.unwrap_or_default(),
                    requests: requests.unwrap_or_default(),
                    rooms: rooms.unwrap_or_default(),
                    servers: servers.unwrap_or_default(),
                    calls: calls.unwrap_or_default(),
                    active_calls: active.unwrap_or_default(),
                })
            },
            move |lists| Ui::Lists(gen, lists),
        )
    }

    fn load_roles(&self, id: i64) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        let api = online.api.clone();
        let gen = self.generation;
        Task::perform(
            async move {
                api.get::<Vec<belka_protocol::ServerRole>>(&format!("/servers/{id}/roles"))
                    .await
                    .map_err(error)
            },
            move |value| Ui::Roles(gen, id, value),
        )
    }

    fn load_channels(&self, id: i64) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        let api = online.api.clone();
        let gen = self.generation;
        Task::perform(
            async move {
                api.get(&format!("/servers/{id}/channels"))
                    .await
                    .map_err(error)
            },
            move |value| Ui::Channels(gen, id, value),
        )
    }

    fn get_config(&self) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        let api = online.api.clone();
        let gen = self.generation;
        Task::perform(
            async move { api.get::<RtcConfig>("/rtc-config").await.ok() },
            move |result| Ui::Configure(gen, result),
        )
    }

    fn clear_chat(&mut self) {
        if let Some(id) = self.room() {
            if !self.draft.is_empty() || self.reply.is_some() {
                self.drafts.insert(id, (std::mem::take(&mut self.draft), self.reply.take()));
            }
        }
        self.active = None;
        self.messages.clear();
        if self.messages.capacity() > 512 {
            self.messages.shrink_to(256);
        }
        self.members.clear();
        self.draft.clear();
        self.reply = None;
        self.highlight = None;
        self.highlight_since = None;
        self.stop_sound = None;
        self.stop_recording = None;
        self.recording_since = None;
        self.playing = None;
        self.voice_loading = None;
        self.voice_played.clear();
        self.voice_errors.clear();
        self.loading = false;
        self.message_status.clear();
        self.media_status.clear();
        self.screen_monitors.clear();
        self.uploading = false;
        self.upload_progress = 0.0;
        self.pending_upload_path = None;
        self.messages_scrolled_armed = false;
        self.older_available = false;
        self.history_floor = 0;
        self.weekly_history = false;
        self.voice_loading = None;
    }

    fn select(&mut self, id: i64, label: String) -> Task<Ui> {
        if self.room() != Some(id) {
            self.clear_chat();
            if let Some((draft, reply)) = self.drafts.remove(&id) { self.draft = draft; self.reply = reply; }
        }
        self.panel = Panel::Chat;
        self.active = Some((id, label));
        self.status.clear();
        Task::batch([
            self.load_chat(id, false),
            self.load_members(id),
            self.mark_read(),
        ])
    }

    fn load_chat(&mut self, id: i64, older: bool) -> Task<Ui> {
        let Some(online) = self.online.clone() else {
            return Task::none();
        };
        let mut path = format!("/conversations/{id}/messages");
        if older {
            if self.loading {
                return Task::none();
            }
            let Some(first) = self.messages.first() else {
                return Task::none();
            };
            path.push_str(&format!("?before={}", first.wire.id));
        }
        self.loading = true;
        self.revision = self.revision.wrapping_add(1);
        let (gen, rev) = (self.generation, self.revision);
        Task::perform(
            async move {
                let (messages, headers) = online
                    .api
                    .get_with_headers::<Vec<Message>>(&path)
                    .await
                    .map_err(error)?;
                let floor = headers
                    .get("x-belka-history-floor")
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| value.parse::<i64>().ok())
                    .unwrap_or(0);
                let weekly = headers
                    .get("x-belka-weekly-history")
                    .and_then(|value| value.to_str().ok())
                    .is_some_and(|value| value == "1");
                let messages: Vec<ChatMessage> = messages
                    .into_iter()
                    .map(|m| ChatMessage::new(&m, &online))
                    .collect();
                Ok((messages, floor, weekly))
            },
            move |result| Ui::Loaded(gen, rev, id, older, result),
        )
    }

    /// Участники загружаются отдельно от истории: медленный/отказавший
    /// `/members` не задерживает и не прячет сообщения открытого чата.
    fn load_members(&self, id: i64) -> Task<Ui> {
        let Some(online) = self.online.clone() else {
            return Task::none();
        };
        let server_id = self.server;
        let gen = self.generation;
        Task::perform(
            async move {
                if let Some(server) = server_id {
                    online.api.get(&format!("/servers/{server}/members")).await
                } else {
                    online.api.get(&format!("/conversations/{id}/members")).await
                }
                .map_err(error)
            },
            move |result| Ui::Members(gen, id, result),
        )
    }

    fn insert_message(&mut self, message: ChatMessage) {
        match self
            .messages
            .binary_search_by_key(&message.wire.id, |m| m.wire.id)
        {
            Ok(index) => self.messages[index] = message,
            Err(index) => self.messages.insert(index, message),
        }
    }

    fn mark_read(&mut self) -> Task<Ui> {
        let (Some(id), Some(online)) = (self.room(), &self.online) else {
            return Task::none();
        };
        if !self.window_focused || self.panel != Panel::Chat {
            return Task::none();
        }
        if self
            .last_read_mark
            .is_some_and(|last| last.elapsed() < Duration::from_millis(700))
        {
            return Task::none();
        }
        self.last_read_mark = Some(Instant::now());
        let api = online.api.clone();
        let gen = self.generation;
        Task::perform(
            async move { post_empty(&api, &format!("/conversations/{id}/read")).await },
            move |result| {
                if result.is_ok() {
                    Ui::Read(gen)
                } else {
                    Ui::Finished(gen, result.map(|_| None).map_err(error))
                }
            },
        )
    }

    pub fn muted_by_server(&self) -> bool {
        self.mute_until.is_some_and(|until| until > Instant::now())
    }

    fn mute_time(&self) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        let api = online.api.clone();
        let gen = self.generation;
        Task::perform(
            async move {
                api.get::<Value>("/message-mute")
                    .await
                    .ok()
                    .and_then(|v| v["seconds"].as_u64())
            },
            move |value| value.map_or(Ui::Noop, |seconds| Ui::MuteTime(gen, seconds)),
        )
    }

    fn send(&mut self) -> Task<Ui> {
        let (Some(online), Some(id)) = (self.online.clone(), self.room()) else {
            return Task::none();
        };
        if self.sending
            || self.muted_by_server()
            || self.draft.is_empty()
            || self.draft.chars().count() > self.message_limit
        {
            return Task::none();
        }
        let trimmed = self.draft.trim();
        let plain = if trimmed.is_empty() {
            self.draft.clone()
        } else {
            trimmed.to_owned()
        };
        let text = if let Some(reply) = &self.reply {
            match serde_json::to_string(&ReplyMessage {
                belka_reply_v1: reply.clone(),
                text: plain,
            }) {
                Ok(text) => text,
                Err(e) => {
                    self.status = e.to_string();
                    return Task::none();
                }
            }
        } else {
            plain
        };
        if text.len() > belka_protocol::MAX_CIPHERTEXT - 16
            || text.chars().count() > self.message_limit
        {
            self.status = self.language.get("Message is too long").into();
            return Task::none();
        }
        let now = Instant::now();
        self.message_retries.retain(|_, (_, _, at)| at.elapsed() < Duration::from_secs(3600));
        if self.message_retries.len() >= 128 && !self.message_retries.contains_key(&id) { self.message_retries.clear(); }
        let request_id = if let Some((_previous, key, _)) = self.message_retries.get(&id).filter(|(previous, _, _)| previous == &text) {
            key.clone()
        } else {
            match belka_crypto::message_request_id() {
                Ok(key) => key,
                Err(e) => { self.status = e.to_string(); return Task::none(); }
            }
        };
        self.message_retries.insert(id, (text.clone(), request_id.clone(), now));
        self.last_send = Some(Instant::now());
        self.sending = true;
        self.status.clear();
        let draft = std::mem::take(&mut self.draft);
        let reply_id = self.reply.take();
        let gen = self.generation;
        Task::perform(
            async move {
                (
                    draft,
                    reply_id,
                    online
                        .api
                        .send_encrypted_with_id(&online.session, online.pins.as_ref(), id, &text, &request_id)
                        .await
                        .map_err(error),
                )
            },
            move |(draft, reply_id, result)| Ui::SentDraft(gen, id, draft, reply_id, result),
        )
    }

    fn search(&mut self) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        let query = self.search.trim().to_owned();
        if query.is_empty() {
            self.found.clear();
            self.search_loading = false;
            return Task::none();
        }
        self.search_loading = true;
        let path = format!(
            "/users?{}",
            url::form_urlencoded::Serializer::new(String::new())
                .append_pair("query", &query)
                .finish()
        );
        let api = online.api.clone();
        let gen = self.generation;
        Task::perform(
            async move { api.get(&path).await.map_err(error) },
            move |result| Ui::Found(gen, query.clone(), result),
        )
    }

    fn action(&mut self, action: Action) -> Task<Ui> {
        if let Action::OpenServer(id) = &action {
            let id = *id;
            self.dialogs.clear();
            return self.update(Ui::Server(id));
        }
        if let Action::CreateInvite(server) = &action {
            let server = *server;
            let Some(online) = &self.online else {
                return Task::none();
            };
            let api = online.api.clone();
            let gen = self.generation;
            self.dialogs.clear();
            return Task::perform(
                async move {
                    api.post(
                        &format!("/servers/{server}/invite"),
                        &json!({ "expires_hours": 24, "max_uses": 1 }),
                    )
                    .await?
                    .json::<belka_protocol::InvitePreview>()
                    .await
                    .map_err(belka_api::Error::from)
                },
                move |result| Ui::InviteCreated(gen, server, result.map_err(error)),
            );
        }
        if let Action::UpdateBio(value) = &action {
            if value.chars().count() > 100 {
                self.status = self
                    .language
                    .get("About me is longer than 100 characters")
                    .into();
                return Task::none();
            }
            let lowered = value.to_lowercase();
            if lowered.contains("http://")
                || lowered.contains("https://")
                || lowered.contains("www.")
                || lowered.contains("://")
            {
                self.status = self
                    .language
                    .get("Links in the bio are prohibited — apply for a badge")
                    .into();
                return Task::none();
            }
        }
        if let Action::RenameServer(_, value) = &action {
            let count = value.trim().chars().count();
            if !(2..=48).contains(&count) {
                self.status = self.language.get("Server name: 2–48 characters").into();
                return Task::none();
            }
        }
        if let Action::CreateChannel(_, _) = &action {
            if self.channel_name.trim().is_empty() {
                self.status = self.language.get("Enter a channel name").into();
                return Task::none();
            }
        }
        if let Action::SaveRole(_, _) = &action {
            let count = self.role_name.trim().chars().count();
            if !(1..=32).contains(&count) {
                self.status = self.language.get("Role name: 1–32 characters").into();
                return Task::none();
            }
        }
        if let Action::Nickname = &action {
            let count = self.nickname.trim().chars().count();
            if count < 2 {
                self.status = self.language.get("Nickname is too short").into();
                return Task::none();
            }
            if count > 32 {
                self.status = self.language.get("Nickname is too long").into();
                return Task::none();
            }
        }
        if let Action::DeleteServer(server) = &action {
            if matches!(self.dialogs.last(), Some(Dialog::PublicServers)) {
                // Public-server deletion removes a row and keeps the modal open.
            } else {
                self.dialogs.clear();
            }
            let server = *server;
            if self.server == Some(server) {
                self.server = None;
                self.channels.clear();
                self.roles.clear();
                self.console_members.clear();
                self.console_loaded = None;
                if self
                    .active
                    .as_ref()
                    .is_some_and(|(id, _)| self.conversations.iter().all(|c| c.id != *id))
                {
                    self.clear_chat();
                }
            }
        }
        self.pending_profile_delete = match &action {
            Action::AdminDeleteUser(id, _) => Some(*id),
            _ => None,
        };
        self.pending_presence = None;
        if let Action::SetPresence(status) = &action {
            let previous = self.own_raw_status().to_string();
            self.presence_previous = Some(previous.clone());
            self.pending_presence = Some((*status, previous));
        }
        if matches!(self.dialogs.last(), Some(Dialog::ServerConsole(_))) {
            self.console_status.clear();
        }
        self.pending_profile_save =
            matches!(&action, Action::UpdateBio(_) | Action::UpdateDmPolicy(_));
        self.pending_channel_create = matches!(&action, Action::CreateChannel(_, _));
        self.pending_member_role = match &action {
            Action::AssignRole(_, user, _) => Some(*user),
            _ => None,
        };
        self.pending_moderation = match &action {
            Action::KickMember(_, user, _) => Some(*user),
            _ => None,
        };
        self.refresh_search_on_finish = matches!(&action, Action::AddFriend(_));
        self.pending_admin_action = matches!(
            &action,
            Action::SaveAdmin(_) | Action::AdminCleanup | Action::InstallUpdate
        );
        self.profile_action_pending = matches!(
            &action,
            Action::GrantBadge(_, _)
                | Action::RemoveBadge(_, _, _)
                | Action::GrantAdmin(_, _)
                | Action::AdminDeleteUser(_, _)
        );
        self.badge_review_pending = match &action {
            Action::ReviewBadge(id, _) => Some(*id),
            _ => None,
        };
        self.pending_join_server = matches!(
            &action,
            Action::JoinCode(_) | Action::JoinServer | Action::JoinPublicServer(_)
        );
        self.pending_leave_server = match &action {
            Action::LeaveServer(id) => Some(*id),
            _ => None,
        };
        let keep_dialog = matches!(
            self.dialogs.last(),
            Some(
                Dialog::PatchNotes
                    | Dialog::PublicServers
                    | Dialog::BadgeRequests
                    | Dialog::Donation
                    | Dialog::ConfigurePayment
                    | Dialog::ServerConsole(_)
            )
        );
        if !keep_dialog {
            self.dialogs.clear();
        }
        let Some(online) = &self.online else {
            return Task::none();
        };
        let api = online.api.clone();
        let pins = online.pins.clone();
        let session = online.session.clone();
        let local_username = online.session.username.clone();
        let account_username = online.session.username.clone();
        let gen = self.generation;
        let room = self.room();
        let voice = self.call.as_ref().map(|c| c.room);
        let name = self.name.trim().to_owned();
        let invite = self.invite.trim().to_owned();
        let nickname = self.nickname.trim().to_owned();
        let group_user = self.group_user.trim().to_owned();
        let delete_password = self.delete_password.clone();
        let delete_totp = self.delete_totp.clone();
        let badge_url = self.badge_url.trim().to_owned();
        let badge_note = self.badge_note.trim().to_owned();
        let bio = self.bio.trim().to_owned();
        let dm_policy = self.dm_policy.clone();
        let role_name = self.role_name.trim().to_owned();
        let role_color = self.role_color.trim().to_owned();
        let role_rank = self
            .role_rank
            .trim()
            .parse::<i64>()
            .unwrap_or(0)
            .clamp(0, 99);
        let role_permissions = self.role_permissions;
        let channel_name = self.channel_name.trim().to_owned();
        let key_peers = self.key_peers.clone();
        let patch_version = self.patch_version.trim().to_owned();
        let patch_title = self.patch_title.trim().to_owned();
        let patch_body = self.patch_body.trim().to_owned();
        let donation_url = self.donation_url.trim().to_owned();
        let public_join_name = match &action {
            Action::JoinPublicServer(id) => self
                .public_servers
                .iter()
                .find(|server| server.id == *id)
                .map(|server| server.name.clone())
                .unwrap_or_default(),
            _ => String::new(),
        };
        if matches!(action, Action::AdminCleanup) {
            self.cleanup_pending = true;
        }
        if matches!(
            &action,
            Action::PatchNoteCreate(_, _, _) | Action::PatchNoteSave(_, _)
        ) {
            self.patch_error.clear();
        }
        if matches!(&action, Action::DonationSave(_)) {
            self.donation_error.clear();
        }
        if matches!(
            &action,
            Action::JoinCode(_) | Action::JoinServer | Action::JoinPublicServer(_)
        ) {
            // close public/invite modals on success in Finished
        }
        self.reaction_pending = match &action {
            Action::Reaction(id, _) => Some(*id),
            _ => None,
        };
        self.pending_success = match &action {
            Action::InstallUpdate => Some("Server update started"),
            Action::RequestBadge("sponsor") => Some("Donation submitted for review"),
            Action::RequestBadge(_) => Some("Application sent to Belka admins"),
            Action::ReviewBadge(_, true) => Some("Badge granted"),
            Action::ReviewBadge(_, false) => Some("Request declined"),
            Action::PatchNoteSave(_, _) | Action::PatchNoteCreate(_, _, _) => {
                Some("Patch note saved")
            }
            Action::DonationSave(_) => Some("Payment settings saved"),
            Action::JoinCode(_) | Action::JoinServer => None,
            Action::JoinPublicServer(_) => None,
            Action::InviteFriend(_, _) | Action::InviteToVoice(_) => Some("Invitation sent"),
            Action::BlockUser(_, true) => Some("User blocked"),
            Action::BlockUser(_, false) => Some("User unblocked"),
            Action::DeleteVoice(_) => Some("Voice message deleted"),
            Action::DeleteConversation(_) => Some("Conversation deleted"),
            Action::UpdateBio(_) | Action::UpdateDmPolicy(_) => Some("Saved"),
            Action::ResetPin(_) => Some("Key pin reset"),
            Action::Nickname => Some("Nickname updated"),
            Action::AdminDeleteUser(_, _) => Some("Account deleted"),
            Action::DeleteRole(_, _) => Some("Role deleted"),
            Action::AssignRole(_, _, _) => Some("Role updated"),
            Action::RemoveFriend(_) => Some("Friend removed"),
            Action::RenameServer(_, _) => Some("Server name saved"),
            Action::DeleteServer(_) => Some("Server deleted"),
            Action::LeaveServer(_) => Some("You left the server"),
            Action::GrantAdmin(_, _) => Some("Administrator granted"),
            Action::GrantBadge(_, _) => Some("Tester badge granted"),
            Action::RemoveBadge(_, kind, _) if kind == "artist" => Some("Artist badge removed"),
            Action::RemoveBadge(_, kind, _) if kind == "sponsor" => Some("Sponsor badge removed"),
            Action::RemoveBadge(_, _, _) => Some("Tester badge removed"),
            Action::SaveAdmin(_) => Some("Limits saved"),
            Action::AdminCleanup => Some("Messages cleared"),
            Action::KickMember(_, _, "kick") => Some("Member kicked"),
            Action::KickMember(_, _, "ban") => Some("Member banned"),
            Action::KickMember(_, _, "unban") => Some("Member unbanned"),
            _ => None,
        };
        Task::perform(
            async move {
                let result = match action {
                    Action::Dm(username) => api
                        .post("/dm", &json!({ "username": username }))
                        .await?
                        .json::<Conversation>()
                        .await
                        .map(|c| Some((c.id, c.name.unwrap_or(username))))
                        .map_err(belka_api::Error::from),
                    Action::AddFriend(username) => api
                        .post("/friends/requests", &json!({ "username": username }))
                        .await
                        .map(|_| None),
                    Action::FriendReply(id, accept) => post_empty(
                        &api,
                        &format!(
                            "/friends/requests/{id}/{}",
                            if accept { "accept" } else { "decline" }
                        ),
                    )
                    .await
                    .map(|_| None),
                    Action::RoomReply(id, accept) => post_empty(
                        &api,
                        &format!(
                            "/room-invites/{id}/{}",
                            if accept { "accept" } else { "decline" }
                        ),
                    )
                    .await
                    .map(|_| None),
                    Action::CreateRoom => api
                        .post("/rooms", &json!({ "name": name }))
                        .await?
                        .json::<Conversation>()
                        .await
                        .map(|c| Some((c.id, c.name.unwrap_or(name))))
                        .map_err(belka_api::Error::from),
                    Action::CreateServer => api
                        .post("/servers", &json!({ "name": name }))
                        .await
                        .map(|_| None),
                    Action::InviteToGroup(room) => api
                        .post(
                            &format!("/rooms/{room}/members"),
                            &json!({ "username": group_user }),
                        )
                        .await
                        .map(|_| None),
                    Action::CreateChannel(server, kind) => api
                        .post(
                            &format!("/servers/{server}/channels"),
                            &json!({ "name": channel_name, "kind": kind }),
                        )
                        .await
                        .map(|_| None),
                    Action::DeleteChannel(server, channel) => api
                        .delete(&format!("/servers/{server}/channels/{channel}"))
                        .await
                        .map(|_| None),
                    Action::InviteFriend(server, username) => {
                        let invite: belka_protocol::InvitePreview = api
                            .post(
                                &format!("/servers/{server}/invite"),
                                &json!({ "expires_hours": 24, "max_uses": 1 }),
                            )
                            .await?
                            .json()
                            .await?;
                        let dm: Conversation = api
                            .post("/dm", &json!({ "username": username }))
                            .await?
                            .json()
                            .await?;
                        let link = format!("{}?invite={}", api.origin(), invite.code);
                        api.send_encrypted(&session, pins.as_ref(), dm.id, &link)
                            .await?;
                        Ok(None)
                    }
                    Action::JoinServer => {
                        let code = invite_code_from_input(invite.trim());
                        if code.is_empty()
                            || !code
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                        {
                            return Err(belka_api::Error::Endpoint);
                        }
                        join_invite(&api, &code).await
                    }
                    Action::JoinCode(code) => join_invite(&api, &code).await,
                    Action::SetPresence(status) => api
                        .post("/me/presence", &json!({ "status": status }))
                        .await
                        .map(|_| None),
                    Action::Nickname => api
                        .post("/me/nickname", &json!({ "nickname": nickname }))
                        .await
                        .map(|_| None),
                    Action::AdminDeleteUser(id, _) => api
                        .delete(&format!("/admin/users/{id}"))
                        .await
                        .map(|_| None),
                    Action::SaveRole(server, role_id) => {
                        let body = json!({
                            "name": role_name,
                            "color": role_color,
                            "rank": role_rank,
                            "permissions": role_permissions,
                        });
                        let path = match role_id {
                            Some(role_id) => format!("/servers/{server}/roles/{role_id}"),
                            None => format!("/servers/{server}/roles"),
                        };
                        api.post(&path, &body).await.map(|_| None)
                    }
                    Action::RemoveFriend(id) => api
                        .delete(&format!("/friends/{id}"))
                        .await
                        .map(|_| None),
                    Action::RenameServer(server, value) => api
                        .post(&format!("/servers/{server}"), &json!({ "name": value }))
                        .await
                        .map(|_| None),
                    Action::DeleteServer(server) => api
                        .delete(&format!("/servers/{server}"))
                        .await
                        .map(|_| None),
                    Action::LeaveServer(server) => api
                        .post(&format!("/servers/{server}/leave"), &json!({}))
                        .await
                        .map(|_| None),
                    Action::GrantAdmin(id, confirm) => api
                        .post(
                            &format!("/admin/users/{id}/grant-admin"),
                            &json!({ "confirm": confirm }),
                        )
                        .await
                        .map(|_| None),
                    Action::SaveAdmin(settings) => api
                        .post("/admin/settings", &settings)
                        .await
                        .map(|_| None),
                    Action::AdminCleanup => {
                        post_empty(&api, "/admin/cleanup-now").await.map(|_| None)
                    }
                    Action::DeleteRole(server, role_id) => api
                        .delete(&format!("/servers/{server}/roles/{role_id}"))
                        .await
                        .map(|_| None),
                    Action::AssignRole(server, user_id, role_id) => api
                        .post(
                            &format!("/servers/{server}/members/{user_id}/role"),
                            &json!({ "role_id": role_id }),
                        )
                        .await
                        .map(|_| None),
                    Action::Reaction(id, emoji) => match room {
                        Some(room) => api
                            .post(
                                &format!("/conversations/{room}/messages/{id}/reactions"),
                                &json!({ "emoji": emoji }),
                            )
                            .await
                            .map(|_| None),
                        None => Ok(None),
                    },
                    Action::DeleteMessage(id) => match room {
                        Some(room) => api
                            .delete(&format!("/conversations/{room}/messages/{id}"))
                            .await
                            .map(|_| None),
                        None => Ok(None),
                    },
                    Action::DeleteConversation(id) => api
                        .delete(&format!("/conversations/{id}"))
                        .await
                        .map(|_| None),
                    Action::DeleteVoice(id) => api
                        .delete(&format!("/voice-messages/{id}"))
                        .await
                        .map(|_| None),
                    Action::InstallUpdate => {
                        post_empty(&api, "/admin/install-update?force=1")
                            .await
                            .map(|_| None)
                    }
                    Action::InviteToVoice(username) => {
                        let Some(room) = voice else {
                            return Ok(None);
                        };
                        let path = format!(
                            "/users?{}",
                            url::form_urlencoded::Serializer::new(String::new())
                                .append_pair("query", &username)
                                .finish()
                        );
                        let users: Vec<Profile> = api.get(&path).await?;
                        let user = users
                            .iter()
                            .find(|user| user.username == username)
                            .ok_or(belka_api::Error::Forbidden)?;
                        api.post(
                            "/call-invites",
                            &json!({ "voice_conversation_id": room, "to_user": user.id }),
                        )
                        .await
                        .map(|_| None)
                    }
                    Action::BlockUser(id, block) => {
                        if block {
                            post_empty(&api, &format!("/users/{id}/block"))
                                .await
                                .map(|_| None)
                        } else {
                            api.delete(&format!("/users/{id}/block"))
                                .await
                                .map(|_| None)
                        }
                    }
                    Action::ResetPin(id) => {
                        if let Some(peer) = key_peers.iter().find(|peer| peer.user_id == id) {
                            pins.reset(&local_username, peer)
                                .map_err(belka_api::Error::Crypto)?;
                        }
                        Ok(None)
                    }
                    Action::DeleteAccount => {
                        let secret = tokio::task::spawn_blocking(move || {
                            belka_crypto::login_secret(&account_username, &delete_password)
                        })
                        .await
                        .map_err(|_| belka_api::Error::Worker)??;
                        let body = json!({
                            "password": secret.as_str(),
                            "totp_code": (!delete_totp.is_empty()).then(|| delete_totp.as_str()),
                        });
                        api.delete_body("/me", &body).await?;
                        Ok(None)
                    }
                    Action::JoinPublicServer(id) => {
                        let joined: Value = api
                            .post(&format!("/public-servers/{id}/join"), &json!({}))
                            .await?
                            .json()
                            .await?;
                        let server_id = joined
                            .get("server_id")
                            .and_then(Value::as_i64)
                            .unwrap_or(id);
                        Ok(Some((server_id, public_join_name)))
                    }

                    Action::OpenServer(_) | Action::CreateInvite(_) => Ok(None),
                    Action::RequestBadge(kind) => api
                        .post(
                            "/badge/request",
                            &json!({ "kind": kind, "url": badge_url, "note": badge_note }),
                        )
                        .await
                        .map(|_| None),
                    Action::ReviewBadge(id, approve) => api
                        .post(
                            &format!("/badge/requests/{id}/review"),
                            &json!({ "approve": approve }),
                        )
                        .await
                        .map(|_| None),
                    Action::RemoveBadge(id, kind, _) => api
                        .post(
                            &format!("/admin/users/{id}/badge"),
                            &json!({ "kind": kind }),
                        )
                        .await
                        .map(|_| None),
                    Action::GrantBadge(id, kind) => api
                        .post(
                            &format!("/admin/users/{id}/badge/grant"),
                            &json!({ "kind": kind }),
                        )
                        .await
                        .map(|_| None),
                    Action::KickMember(server, user_id, action) => api
                        .post(
                            &format!("/servers/{server}/members/{user_id}"),
                            &json!({ "action": action }),
                        )
                        .await
                        .map(|_| None),
                    Action::VoiceMute(room, user_id, muted) => api
                        .post(
                            &format!("/voice/{room}/mute/{user_id}"),
                            &json!({ "muted": muted }),
                        )
                        .await
                        .map(|_| None),
                    Action::UpdateBio(value) => api
                        .post(
                            "/profile",
                            &json!({ "bio": value, "dm_policy": dm_policy }),
                        )
                        .await
                        .map(|_| None),
                    Action::UpdateDmPolicy(value) => api
                        .post("/profile", &json!({ "bio": bio, "dm_policy": value }))
                        .await
                        .map(|_| None),
                    Action::PatchNoteSave(id, body) => api
                        .post(&format!("/patch-notes/{id}"), &json!({ "body": body }))
                        .await
                        .map(|_| None),
                    Action::PatchNoteCreate(version, title, body) => api
                        .post(
                            "/patch-notes",
                            &json!({ "version": version, "title": title, "body": body }),
                        )
                        .await
                        .map(|_| None),
                    Action::DonationSave(_) => api
                        .post(
                            "/donation",
                            &json!({ "url": donation_url, "links": { "sbp": "", "card": "", "eur": "", "usd": "" } }),
                        )
                        .await
                        .map(|_| None),
                    Action::OpenLink(url) => {
                        if open::that_detached(url).is_err() {
                            return Err(belka_api::Error::Endpoint);
                        }
                        Ok(None)
                    }
                };
                let _ = (patch_version, patch_title, patch_body);
                result
            },
            move |result| Ui::Finished(gen, result.map_err(error)),
        )
    }

    fn keys(&self) -> Task<Ui> {
        let (Some(id), Some(online)) = (self.room(), &self.online) else {
            return Task::none();
        };
        let gen = self.generation;
        let api = online.api.clone();
        Task::perform(
            async move {
                let members: Vec<Peer> = api
                    .get(&format!("/conversations/{id}/keys"))
                    .await
                    .map_err(error)?;
                let keys = members
                    .iter()
                    .map(|m| {
                        let name = if m.avatar_emoji.is_empty() {
                            m.username.clone()
                        } else {
                            format!("{} {}", m.avatar_emoji, m.username)
                        };
                        Ok((
                            name,
                            belka_crypto::fingerprint(&m.crypto_public_key).map_err(error)?,
                        ))
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                Ok((keys, members))
            },
            move |result| Ui::GetKeys(gen, id, result),
        )
    }

    fn upload(&mut self) -> Task<Ui> {
        let Some(id) = self.room() else {
            return Task::none();
        };
        let Some(path) = self.pending_upload_path.take() else {
            return Task::none();
        };
        self.uploading = true;
        self.upload_progress = 0.0;
        self.message_status = self.language.get("Uploading…").to_owned();
        let gen = self.generation;
        Task::perform(
            async move {
                let text = belka_api::upload_file(path).await.map_err(error)?;
                Ok(Some(text))
            },
            move |result| Ui::Uploaded(gen, id, result),
        )
    }

    pub fn voice_owner(&self, voice_id: i64) -> Option<i64> {
        self.messages
            .iter()
            .find(|item| {
                item.voice
                    .as_ref()
                    .is_some_and(|voice| voice.id == voice_id)
            })
            .map(|item| item.wire.sender.user_id)
    }

    fn next_unplayed_voice(&self, current_id: i64) -> Option<i64> {
        let index = self.messages.iter().position(|item| {
            item.voice
                .as_ref()
                .is_some_and(|voice| voice.id == current_id)
        })?;
        self.messages[index + 1..]
            .iter()
            .filter_map(|item| item.voice.as_ref())
            .find(|voice| {
                !self.voice_played.contains(&voice.id)
                    && !self.voice_errors.contains_key(&voice.id)
                    && self.voice_owner(voice.id) != self.mine()
            })
            .map(|voice| voice.id)
    }

    fn voice_clip(&mut self, id: i64) -> Task<Ui> {
        self.stop_sound = None;
        self.playback_sequence = self.playback_sequence.wrapping_add(1);
        if self.playing.take() == Some(id) || self.voice_loading.take() == Some(id) {
            return Task::none();
        }
        let Some(online) = &self.online else {
            return Task::none();
        };
        let api = online.api.clone();
        let voice = self
            .messages
            .iter()
            .find_map(|item| item.voice.as_ref().filter(|voice| voice.id == id))
            .cloned();
        let (gen, sequence) = (self.generation, self.playback_sequence);
        self.playing = None;
        self.voice_loading = Some(id);
        self.voice_errors.remove(&id);
        Task::perform(
            async move {
                let mut bytes = api
                    .get_bytes(&format!("/voice-messages/{id}"))
                    .await
                    .map_err(error)?;
                if let Some(key) = voice.as_ref().and_then(|voice| voice.key.as_deref()) {
                    if bytes.len() > 1_000_028 {
                        return Err("Invalid encrypted voice message".to_owned());
                    }
                    bytes = belka_crypto::open_blob("voice", key, &bytes)
                        .map_err(error)?;
                }
                Ok(bytes)
            },
            move |bytes| Ui::VoiceClip(gen, sequence, id, bytes),
        )
    }

    fn server_event(&mut self, update: &Update) -> Task<Ui> {
        match update {
            Update::Link(Link::Connected) => {
                self.alternate_task.take();
                self.alternate_pending = false;
                self.recovery_task.take();
                self.watchdog_failures = 0;
                self.connected = true;
                self.swap_guard = None;
                if let Some(call) = &self.call {
                    if call.phase == CallPhase::Active {
                        self.join(call.room);
                    }
                }
                if let Some(room) = self.room() {
                    let mut tasks = vec![
                        self.refresh(),
                        self.directory(),
                        self.load_chat(room, false),
                        self.load_members(room),
                    ];
                    if let Some(server) = self.server {
                        tasks.push(self.load_roles(server));
                    }
                    return Task::batch(tasks);
                }
                return Task::batch([self.refresh(), self.directory()]);
            }
            Update::Link(Link::Disconnected) => {
                self.connected = false;
                self.stop_media = None;
                self.stop_rtc();
                if let Some(call) = &mut self.call {
                    call.ready = false;
                    call.resume_sources.extend(call.captures.keys().copied());
                    call.captures.clear();
                    call.video_tx = None;
                }
                return self.alternate_route();
            }
            Update::Link(Link::Expired)
            | Update::Event(Event::SessionsChanged(_) | Event::SessionRevoked(_)) => {
                let previous = self.online.clone();
                let network = self.settings.network;
                self.disallow_restoration();
                self.reset();
                self.status = self.language.get("Session expired. Log in again.").into();
                if let Some(online) = previous {
                    return Task::perform(forget_saved(network, online), |_| Ui::Noop);
                }
            }
            Update::Event(Event::Message(message)) => {
                let other = self.mine() != Some(message.sender.user_id);
                let system_call = message
                    .system
                    .as_ref()
                    .filter(|system| system.kind == "call");
                // A missed call notifies the callee; ended call cards are silent
                // history entries and must not ping the caller or other members.
                let notify_other = match system_call {
                    Some(system) => {
                        system.status == "missed"
                            && self.mine() != Some(system.caller_id)
                    }
                    None => other,
                };
                let open = self.room() == Some(message.conversation_id);
                self.conversation_activity
                    .insert(message.conversation_id, message.created_at);
                self.sort_conversations();
                let mut tasks = vec![];
                if open {
                    if let Some(item) = self
                        .online
                        .as_ref()
                        .map(|online| ChatMessage::new(message, online))
                    {
                        if other && self.settings.autoplay && self.window_focused {
                            if let Some(voice) = &item.voice {
                                tasks.push(self.voice_clip(voice.id));
                            }
                        }
                        for code in item.invite_codes.clone() {
                            if !self.invite_previews.contains_key(&code) {
                                tasks.push(self.load_preview(code));
                            }
                        }
                        self.insert_message(item);
                        tasks.push(scrollable::snap_to(
                            message_scroll(),
                            scrollable::RelativeOffset::END,
                        ));
                    }
                    if self.messages.is_empty() && !self.loading {
                        tasks.push(self.load_chat(message.conversation_id, false));
                    }
                }
                if notify_other {
                    self.notify(message, open);
                    if open && self.window_focused && self.panel == Panel::Chat {
                        tasks.push(self.mark_read());
                    } else {
                        tasks.push(self.refresh());
                    }
                }
                return Task::batch(tasks);
            }
            Update::Event(Event::Presence(presence)) => {
                self.presence.insert(presence.user_id, presence.clone());
                for member in &mut self.members {
                    if member.user_id == presence.user_id {
                        member.online = presence.online;
                        member.presence_status = presence.status.clone();
                    }
                }
                for friend in &mut Arc::make_mut(&mut self.lists).friends {
                    if friend.id == presence.user_id {
                        friend.online = presence.online;
                        friend.presence_status = presence.status.clone();
                    }
                }
            }
            Update::Event(Event::MessageMuted(_)) => return self.mute_time(),
            Update::Event(Event::AccountDeleted(event)) => {
                if self.mine() == Some(event.user_id) {
                    let previous = self.online.clone();
                    let network = self.settings.network;
                    let self_deleted = self.account_deleting;
                    self.disallow_restoration();
                    self.reset();
                    self.status = self
                        .language
                        .get(if self_deleted {
                            "Account deleted"
                        } else {
                            "Account deleted by an administrator"
                        })
                        .into();
                    return previous.map_or_else(Task::none, |online| {
                        Task::perform(forget_saved(network, online), |_| Ui::Noop)
                    });
                }
                let active_gone = self
                    .room()
                    .is_some_and(|id| event.conversation_ids.contains(&id));
                let call_gone = self
                    .call
                    .as_ref()
                    .is_some_and(|call| event.conversation_ids.contains(&call.room));
                if call_gone {
                    self.stop_call();
                }
                if active_gone || call_gone {
                    self.clear_chat();
                }
                if let Some(server) = self.server {
                    if event.server_ids.contains(&server) {
                        self.server = None;
                        self.channels.clear();
                        self.clear_chat();
                    }
                }
                let chat = self
                    .room()
                    .map_or_else(Task::none, |id| self.load_chat(id, false));
                return Task::batch([self.refresh(), self.directory(), chat]);
            }
            Update::Event(Event::MessageDeleted(event))
                if self.room() == Some(event.conversation_id) =>
            {
                let mut removed = false;
                if let Some(id) = event.message_id {
                    let before = self.messages.len();
                    self.messages.retain(|item| item.wire.id != id);
                    removed |= self.messages.len() != before;
                }
                if let Some(voice_id) = event.voice_id {
                    let before = self.messages.len();
                    self.messages.retain(|item| {
                        item.voice.as_ref().is_none_or(|voice| voice.id != voice_id)
                    });
                    removed |= self.messages.len() != before;
                    self.voice_played.remove(&voice_id);
                    self.voice_errors.remove(&voice_id);
                    if self.playing == Some(voice_id) {
                        self.stop_sound = None;
                        self.playing = None;
                    }
                }
                if !removed && event.message_id.is_none() {
                    self.messages.clear();
                    return self.load_chat(event.conversation_id, false);
                }
            }
            Update::Event(Event::MessageReactions(event))
                if self.room() == Some(event.conversation_id) =>
            {
                if let (Some(online), Some(message_id)) = (&self.online, event.message_id) {
                    let api = online.api.clone();
                    let room = event.conversation_id;
                    let gen = self.generation;
                    return Task::perform(
                        async move {
                            api.get::<Vec<belka_protocol::Reaction>>(&format!(
                                "/conversations/{room}/messages/{message_id}/reactions"
                            ))
                            .await
                            .map_err(error)
                        },
                        move |result| Ui::ReactionsLoaded(gen, room, message_id, result),
                    );
                }
            }
            Update::Event(Event::HistoryReset(event)) => {
                if event
                    .conversation_id
                    .is_none_or(|id| self.room() == Some(id))
                {
                    self.history_reset_at = Some(Instant::now());
                    if let Some(id) = self.room() {
                        self.messages.clear();
                        return self.load_chat(id, false);
                    }
                }
            }
            Update::Event(Event::VoiceDeleted(_)) => {
                if let Some(id) = self.room() {
                    self.messages.clear();
                    return self.load_chat(id, false);
                }
            }
            Update::Event(Event::NicknameChanged(event)) => {
                if !event.nickname.is_empty() {
                    for item in &mut self.messages {
                        if item.wire.sender.user_id == event.user_id {
                            item.wire.display_name = event.nickname.clone();
                        }
                    }
                }
                let chat = self
                    .room()
                    .map_or_else(Task::none, |id| self.load_chat(id, false));
                return Task::batch([self.refresh(), self.directory(), chat]);
            }
            Update::Event(Event::ConversationDeleted(event)) => {
                if self.room() == Some(event.conversation_id) {
                    self.clear_chat();
                }
                if self
                    .call
                    .as_ref()
                    .is_some_and(|call| call.room == event.conversation_id)
                {
                    self.stop_call();
                }
                self.available_calls.remove(&event.conversation_id);
                return Task::batch([
                    self.refresh(),
                    self.directory(),
                    self.server
                        .map_or_else(Task::none, |id| self.load_channels(id)),
                ]);
            }
            Update::Event(
                Event::FriendRequest(_)
                | Event::FriendAccepted(_)
                | Event::FriendDeclined(_)
                | Event::FriendRemoved(_)
                | Event::RoomInvite(_)
                | Event::ConversationCreated(_),
            ) => return Task::batch([self.refresh(), self.directory()]),
            Update::Event(Event::ServerMembershipChanged(data)) => {
                let server_id = data.get("server_id").and_then(Value::as_i64);
                let removed: Vec<i64> = data
                    .get("removed_channels")
                    .and_then(Value::as_array)
                    .map(|items| items.iter().filter_map(Value::as_i64).collect())
                    .unwrap_or_default();
                if let Some(id) = server_id {
                    let selected = self.server == Some(id);
                    let active_in_server = self.active.as_ref().is_some_and(|(room, _)| {
                        self.channels.iter().any(|channel| channel.id == *room)
                    });
                    let call_in_server = self.call.as_ref().is_some_and(|call| {
                        !call.direct && self.channels.iter().any(|channel| channel.id == call.room)
                    });
                    let call_removed = self
                        .call
                        .as_ref()
                        .is_some_and(|call| !call.direct && removed.contains(&call.room));
                    if call_removed || (selected && call_in_server && removed.is_empty()) {
                        self.hangup();
                    }
                    if selected {
                        self.server = None;
                        self.channels.clear();
                        self.roles.clear();
                        self.console_members.clear();
                        self.console_loaded = None;
                    }
                    let active_removed = self
                        .active
                        .as_ref()
                        .is_some_and(|(room, _)| removed.contains(room));
                    if active_removed || (selected && active_in_server && removed.is_empty()) {
                        self.clear_chat();
                    }
                }
                return Task::batch([self.refresh(), self.directory()]);
            }
            Update::Event(
                Event::ServerRosterChanged(_)
                | Event::MemberRoleChanged(_)
                | Event::ChannelCreated(_),
            ) => {
                return Task::batch([
                    self.directory(),
                    self.server
                        .map_or_else(Task::none, |id| self.load_channels(id)),
                ]);
            }
            Update::Event(Event::ChannelDeleted(data)) => {
                if let Some(id) = data.id {
                    if self.room() == Some(id) {
                        self.clear_chat();
                    }
                    if self.call.as_ref().is_some_and(|call| call.room == id) {
                        self.stop_call();
                    }
                }
                return self
                    .server
                    .map_or_else(Task::none, |id| self.load_channels(id));
            }
            Update::Event(Event::CallIncoming(call)) => return self.incoming(call, true),
            Update::Event(Event::CallInvite(call)) => return self.incoming(call, false),
            Update::Event(Event::CallAvailable(call)) => {
                self.available_calls
                    .insert(call.conversation_id, call.group);
                if let Some(active) = &mut self.call {
                    if active.room == call.conversation_id && active.phase == CallPhase::Outgoing {
                        active.phase = CallPhase::Active;
                        self.call_notice = None;
                        self.join(call.conversation_id);
                    }
                }
            }
            Update::Event(Event::CallInviteAccepted(call)) => {
                let task = if self.server.is_some() && self.server == call.server_id {
                    self.load_channels(call.server_id.unwrap_or_default())
                } else {
                    Task::none()
                };
                return Task::batch([self.directory(), task]);
            }
            Update::Event(Event::CallAccepted(event)) => {
                let room = event.conversation_id;
                let mine = self.mine();
                if let Some(call) = &self.call {
                    let _ = mine;
                    if call.phase == CallPhase::Outgoing && call.room == room {
                        self.available_calls.remove(&room);
                        if let Some(call) = &mut self.call {
                            call.phase = CallPhase::Active;
                        }
                        self.call_notice = None;
                        self.join(room);
                    }
                }
            }
            Update::Event(Event::CallMoved(event)) => {
                let previous = event.previous_id.unwrap_or(event.conversation_id);
                let active = self
                    .call
                    .as_ref()
                    .is_some_and(|call| call.room == previous && call.phase != CallPhase::Incoming);
                if active {
                    if let Some(old) = event.previous_id {
                        self.available_calls.remove(&old);
                    }
                    self.available_calls.insert(event.conversation_id, true);
                    self.stop_media = None;
                    self.media_generation = self.media_generation.wrapping_add(1);
                    self.swap_guard = Some(Instant::now());
                    if let Some(call) = &mut self.call {
                        call.room = event.conversation_id;
                        call.phase = CallPhase::Active;
                        call.direct = true;
                        call.group = true;
                        call.invite = None;
                        call.ready = false;
                        call.resume_sources.extend(call.captures.keys().copied());
                        call.captures.clear();
                        call.video_tx = None;
                        call.recipients = None;
                    }
                    let title = event
                        .title
                        .clone()
                        .or_else(|| self.active.as_ref().map(|(_, title)| title.clone()))
                        .unwrap_or_default();
                    let batch = Task::batch([self.select(event.conversation_id, title)]);
                    self.stop_rtc();
                    self.join(event.conversation_id);
                    return batch;
                }
            }
            Update::Event(Event::CallAcceptedElsewhere(event)) => {
                if self.call.as_ref().is_some_and(|call| {
                    call.room == event.conversation_id && call.phase == CallPhase::Incoming
                }) {
                    self.stop_call();
                    self.set_call_notice("Call answered on another device");
                }
            }
            Update::Event(Event::CallEnded(event)) => {
                self.available_calls.remove(&event.conversation_id);
                if self.call.as_ref().is_some_and(|call| {
                    call.room == event.conversation_id
                        || event.invite_id.is_some()
                            && call.invite.as_ref().and_then(|c| c.invite_id) == event.invite_id
                }) {
                    self.stop_call();
                    self.set_call_notice("Call ended");
                }
                return self.directory();
            }
            Update::Event(Event::CallDeclined(event)) => {
                if let Some(id) = event.invite_id {
                    let _ = id;
                    if self.call.as_ref().is_some_and(|call| {
                        call.invite.as_ref().and_then(|c| c.invite_id) == event.invite_id
                    }) {
                        self.stop_call();
                    }
                    return Task::none();
                }
                if self.call.as_ref().is_some_and(|call| {
                    call.room == event.conversation_id || call.phase == CallPhase::Outgoing
                }) {
                    self.stop_call();
                    self.set_call_notice("Call declined");
                }
                self.available_calls.remove(&event.conversation_id);
            }
            Update::Event(Event::CallCancelled(event)) => {
                if self.call.as_ref().is_some_and(|call| {
                    call.room == event.conversation_id
                        || event.invite_id.is_some()
                            && call.invite.as_ref().and_then(|c| c.invite_id) == event.invite_id
                }) {
                    self.stop_call();
                    self.set_call_notice("Call cancelled");
                }
                self.available_calls.remove(&event.conversation_id);
            }
            Update::Event(Event::CallLeft(event)) => {
                if self
                    .call
                    .as_ref()
                    .is_some_and(|call| call.room == event.conversation_id)
                {
                    self.stop_call();
                }
            }
            Update::Event(Event::CallBusy(event)) => {
                if let Some(message) = &event.message {
                    self.status = message.clone();
                }
            }
            Update::Event(Event::CallError(event)) => {
                if event.action.as_deref() == Some("call_add") {
                    if let Some(message) = &event.message {
                        self.status = message.clone();
                    }
                } else if self.call.as_ref().is_some_and(|call| {
                    call.room == event.conversation_id
                        || event.invite_id.is_some()
                            && call.invite.as_ref().and_then(|c| c.invite_id) == event.invite_id
                }) {
                    self.stop_call();
                    let message = event
                        .message
                        .clone()
                        .unwrap_or_else(|| self.language.get("Could not start the call").into());
                    self.status = message.clone();
                    self.call_notice = Some((message, Instant::now()));
                }
            }
            Update::Event(Event::VoiceRoster(roster)) => return self.relay(roster),
            Update::Event(Event::VoicePresence(presence)) => {
                for channel in &mut self.channels {
                    if channel.id == presence.conversation_id {
                        channel.voice_members = presence.members.clone();
                    }
                }
                let own = self.mine().unwrap_or(0);
                let mut rtc_roster = None;
                let mut matched = false;
                let mut admin_muted = self.controls.admin_muted.load(Ordering::Relaxed);
                if let Some(call) = &mut self.call {
                    if call.room == presence.conversation_id {
                        matched = true;
                        call.roster = presence.members.clone();
                        call.speaking = call
                            .roster
                            .iter()
                            .filter(|user| user.speaking)
                            .map(|user| user.user_id)
                            .collect();
                        call.admin_muted = call
                            .roster
                            .iter()
                            .find(|user| user.user_id == own)
                            .is_some_and(|user| user.admin_muted);
                        admin_muted = call.admin_muted;
                        call.rtc_users = call
                            .roster
                            .iter()
                            .filter(|user| !user.reconnecting)
                            .map(|user| user.user_id)
                            .collect();
                        if let Some(tx) = &call.recipients {
                            tx.send_replace(
                                call.roster
                                    .iter()
                                    .filter(|user| user.user_id != own && !user.reconnecting)
                                    .map(|user| user.user_id)
                                    .collect(),
                            );
                        }
                        rtc_roster = Some(call.rtc_users.clone());
                    }
                }
                if matched {
                    self.controls
                        .admin_muted
                        .store(admin_muted, Ordering::Relaxed);
                    if let (Some(rtc), Some(users)) = (&self.rtc, rtc_roster) {
                        let _ = rtc.send(belka_webrtc::Input::Roster(users));
                    }
                    self.broadcast_media_state();
                    self.send_screen_watch();
                }
            }
            Update::Event(Event::VoiceSignal(signal)) => {
                if signal
                    .target_user
                    .is_some_and(|target| Some(target) != self.mine())
                {
                    return Task::none();
                }
                let kind = signal
                    .signal
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if kind == "media" {
                    let camera = signal
                        .signal
                        .get("camera")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let screen = signal
                        .signal
                        .get("screen")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    if let Some(call) = &mut self.call {
                        if call.room == signal.conversation_id {
                            call.remote_media.insert(signal.from_user, (camera, screen));
                        }
                    }
                } else if kind == "screen_watch" {
                    let enabled = signal
                        .signal
                        .get("enabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    if let Some(call) = &mut self.call {
                        if call.room == signal.conversation_id {
                            if enabled {
                                call.remote_screen_watch.insert(signal.from_user);
                            } else {
                                call.remote_screen_watch.remove(&signal.from_user);
                            }
                        }
                    }
                } else if signal.signal.get("rtc").is_some() {
                    if let Some(call) = &mut self.call {
                        if call.room == signal.conversation_id {
                            if let Some(rtc) = &self.rtc {
                                if rtc.send(belka_webrtc::Input::Signal(signal.clone())).is_ok() {
                                    return Task::none();
                                }
                            }
                            // The other client can send its SDP before the media
                            // ticket / RTC configuration reaches this client.
                            if call.rtc_pending_signals.len() < 256 {
                                call.rtc_pending_signals.push(signal.clone());
                            }
                        }
                    }
                }
            }
            Update::Event(Event::VoiceSpeaking(event)) => {
                if let Some(call) = &mut self.call {
                    if call.room == event.conversation_id {
                        if event.speaking {
                            call.speaking.insert(event.user_id);
                        } else {
                            call.speaking.remove(&event.user_id);
                        }
                        if let Some(user) = call
                            .roster
                            .iter_mut()
                            .find(|user| user.user_id == event.user_id)
                        {
                            user.speaking = event.speaking;
                        }
                    }
                }
                for channel in &mut self.channels {
                    if channel.id == event.conversation_id {
                        if let Some(user) = channel
                            .voice_members
                            .iter_mut()
                            .find(|user| user.user_id == event.user_id)
                        {
                            user.speaking = event.speaking;
                        }
                    }
                }
            }
            Update::Event(Event::VoiceUserJoined(event)) => {
                let matched = self
                    .call
                    .as_ref()
                    .is_some_and(|call| call.room == event.conversation_id);
                if matched {
                    let mut rtc_roster = None;
                    if let Some(call) = &mut self.call {
                        call.media_state_sent.remove(&event.user_id);
                        call.screen_watch_sent.remove(&event.user_id);
                        if !call.rtc_users.contains(&event.user_id) {
                            call.rtc_users.push(event.user_id);
                        }
                        if let Some(tx) = &call.recipients {
                            tx.send_modify(|users| {
                                if !users.contains(&event.user_id) { users.push(event.user_id); }
                            });
                        }
                        rtc_roster = Some(call.rtc_users.clone());
                    }
                    if let (Some(rtc), Some(users)) = (&self.rtc, rtc_roster) {
                        let _ = rtc.send(belka_webrtc::Input::Roster(users));
                    }
                    self.broadcast_media_state();
                    self.send_screen_watch();
                }
            }
            Update::Event(Event::VoiceUserLeft(event)) => {
                let matched = self
                    .call
                    .as_ref()
                    .is_some_and(|call| call.room == event.conversation_id);
                if matched {
                    let mut rtc_roster = None;
                    if let Some(call) = &mut self.call {
                        call.roster.retain(|user| user.user_id != event.user_id);
                        call.rtc_users.retain(|id| *id != event.user_id);
                        if let Some(tx) = &call.recipients { tx.send_modify(|users| users.retain(|id| *id != event.user_id)); }
                        call.speaking.remove(&event.user_id);
                        call.media_state_sent.remove(&event.user_id);
                        call.screen_watch_sent.remove(&event.user_id);
                        call.remote_media.remove(&event.user_id);
                        call.remote_screen_watch.remove(&event.user_id);
                        call.zoom.retain(|(user, _)| *user != event.user_id);
                        call.video.retain(|(user, _), _| *user != event.user_id);
                        rtc_roster = Some(call.rtc_users.clone());
                    }
                    if let (Some(rtc), Some(users)) = (&self.rtc, rtc_roster) {
                        let _ = rtc.send(belka_webrtc::Input::Roster(users));
                    }
                }
            }
            Update::Event(Event::VoiceReplaced(event)) => {
                if self
                    .call
                    .as_ref()
                    .is_some_and(|call| call.room == event.conversation_id)
                    && !self
                        .swap_guard
                        .is_some_and(|started| started.elapsed() < Duration::from_secs(8))
                {
                    self.stop_call();
                    self.set_call_notice("Voice is open in another tab");
                }
            }
            Update::Event(Event::VoiceError(value)) => {
                let message = value["message"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| self.language.get("Could not connect to voice").to_owned());
                let room = value["conversation_id"].as_i64();
                if self
                    .call
                    .as_ref()
                    .is_some_and(|call| Some(call.room) == room)
                {
                    self.stop_call();
                }
                self.status = message.clone();
                self.call_notice = Some((message, Instant::now()));
            }
            Update::Event(Event::AdminGranted(event)) => {
                if self.mine() == Some(event.user_id) {
                    self.status = self.language.get("You are now an administrator").into();
                }
                return self.directory();
            }
            Update::Event(Event::BadgeReviewed(event)) => {
                let key = if event.approved {
                    if event.kind == "sponsor" {
                        "Sponsor badge granted"
                    } else {
                        "Artist badge granted"
                    }
                } else {
                    "Badge request declined"
                };
                self.status = self.language.get(key).into();
                return self.directory();
            }
            Update::Event(Event::BadgeChanged(_)) => {
                let chat = self
                    .room()
                    .map_or_else(Task::none, |id| self.load_chat(id, false));
                return Task::batch([self.refresh(), self.directory(), chat]);
            }
            Update::Event(Event::WatchChanged(value)) => {
                self.watch = Some(value.clone());
            }
            _ => {}
        }
        Task::none()
    }

    fn alternate_route(&mut self) -> Task<Ui> {
        let Some(prepared) = self.prepared.clone() else {
            return Task::none();
        };
        if prepared.node.as_ref().is_some_and(|node| node.is_running()) {
            return Task::none();
        }
        if self.settings.network != Network::Ygg
            || self.online.is_none()
            || self.connected
            || self.recovery_task.is_some()
            || self.watchdog_pending
            || self.alternate_pending
            || self
                .last_alternate
                .is_some_and(|last| last.elapsed() < Duration::from_secs(30))
        {
            return Task::none();
        }
        self.alternate_pending = true;
        self.last_alternate = Some(Instant::now());
        if self.call.is_some() {
            self.swap_guard = Some(Instant::now());
        }
        let (gen, socket) = (self.generation, self.socket_generation);
        let proxy = self.settings.proxy.clone();
        let (task, handle) = Task::perform(
            async move {
                let (transport, node) = crate::ygg::alternate_prepared(
                    prepared.api.origin(),
                    &proxy,
                    &prepared.ca,
                    &prepared.api,
                    prepared.node.as_ref(),
                )
                .await?;
                Some(Prepared {
                    api: transport.anonymous(),
                    node,
                    ca: prepared.ca,
                })
            },
            move |candidate| Ui::Alternate(gen, socket, candidate),
        ).abortable();
        self.alternate_task = Some(handle.abort_on_drop());
        task
    }

    fn use_transport(&mut self, prepared: Prepared) -> Task<Ui> {
        if let Some(online) = &self.online {
            let Ok(api) = online.api.move_session_to(prepared.api.anonymous()) else {
                return Task::none();
            };
            self.prepared = Some(prepared);
            self.online = Some(Arc::new(Online {
                api: api.clone(),
                session: online.session.clone(),
                pins: online.pins.clone(),
                saved: online.saved,
            }));
            return self.start_control(api);
        }
        self.prepared = Some(prepared);
        Task::none()
    }

    fn watch_node(&mut self) -> Task<Ui> {
        if self.switch_blocked() {
            self.recovery_task.take();
            self.watchdog_failures = 0;
            return Task::none();
        }
        let Some(prepared) = &self.prepared else {
            return Task::none();
        };
        if self.connected
            || self.alternate_pending
            || prepared.node.is_none()
            || self.watchdog_pending
            || self.recovery_task.is_some()
            || !matches!(self.startup, Startup::Ready)
            || self.busy
            || self.watchdog_due > Instant::now()
        {
            return Task::none();
        }
        self.watchdog_due = Instant::now() + Duration::from_secs(30);
        self.watchdog_pending = true;
        let api = prepared.api.anonymous();
        let (gen, socket) = (self.generation, self.socket_generation);
        Task::perform(async move { ygg::probe(&api).await.is_ok() }, move |ok| {
            Ui::Watchdog(gen, socket, ok)
        })
    }

    fn recover_node(&mut self) -> Task<Ui> {
        if self.connected || self.alternate_pending || self.recovery_task.is_some() { return Task::none(); }
        let Some(prepared) = self.prepared.clone() else {
            return Task::none();
        };
        if prepared.node.as_ref().is_some_and(|node| node.is_running()) {
            return Task::none();
        }
        let (gen, socket) = (self.generation, self.socket_generation);
        let (task, handle) = Task::perform(
            async move {
                let (api, node) = ygg::embedded_fast(prepared.api.origin(), &prepared.ca)
                    .await
                    .ok()?;
                Some(Prepared {
                    api: api.anonymous(),
                    node,
                    ca: prepared.ca,
                })
            },
            move |candidate| Ui::Recovered(gen, socket, candidate),
        )
        .abortable();
        self.recovery_task = Some(handle.abort_on_drop());
        task
    }

    fn notify(&mut self, message: &Message, _open: bool) {
        let now = Instant::now();
        if !self.settings.mute
            && self.settings.notification_sound
            && self.stop_ring.is_none()
            && self
                .last_notice
                .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(800))
            && self
                .last_send
                .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(1500))
        {
            self.last_notice = Some(now);
            belka_media::play(NOTIFICATION.to_vec(), false, None);
        }
        if !self.settings.mute && !self.window_focused {
            let (who, body) = if let Some(system) = message
                .system
                .as_ref()
                .filter(|system| system.kind == "call" && system.status == "missed")
            {
                let who = if system.caller_name.is_empty() {
                    "Belka".to_owned()
                } else {
                    system.caller_name.clone()
                };
                let label = if system.group {
                    "Missed group call"
                } else {
                    "Missed call"
                };
                (who, self.language.get(label).to_owned())
            } else {
                let who = if message.display_name.is_empty() {
                    "Belka".to_owned()
                } else {
                    message.display_name.clone()
                };
                (who, self.language.get("New message").to_owned())
            };
            let conversation = message.conversation_id;
            let tag = format!("belka-msg-{conversation}");
            let _ = std::thread::Builder::new()
                .name("belka-notification".into())
                .spawn(move || {
                    let mut note = notify_rust::Notification::new();
                    note.appname("Belka")
                        .summary(&format!("{who}: {body}"))
                        .body(&body)
                        .id((conversation as u32) & 0x7fff_ffff)
                        .action("default", "Open");
                    #[cfg(all(unix, not(target_os = "macos")))]
                    {
                        note.hint(notify_rust::Hint::Custom("belka-tag".into(), tag))
                            .hint(notify_rust::Hint::Category("im.received".into()));
                    }
                    #[cfg(not(all(unix, not(target_os = "macos"))))]
                    let _ = tag;
                    if let Ok(handle) = note.show() {
                        handle.wait_for_action(|action| {
                            if action == "default" {
                                if let Ok(mut queue) = NOTIFICATION_CLICKS.lock() {
                                    queue.push(conversation);
                                }
                            }
                        });
                    }
                });
        }
    }

    fn command(&self, command: Command) -> bool {
        self.connected && self.ctl.as_ref().is_some_and(|tx| tx.send(command).is_ok())
    }

    fn start_call(&mut self, id: i64, label: String, direct: bool) {
        if self.call.is_some() || !self.connected {
            return;
        }
        self.dialogs.clear();
        self.stop_recording = None;
        self.recording_since = None;
        self.controls
            .push_to_talk
            .store(self.settings.push_to_talk, Ordering::Relaxed);
        self.controls
            .noise
            .store(self.settings.noise_suppression, Ordering::Relaxed);
        self.controls.ptt_held.store(false, Ordering::Relaxed);
        let group = self
            .conversations
            .iter()
            .any(|conversation| conversation.id == id && conversation.kind == "group");
        let phase = if direct {
            CallPhase::Outgoing
        } else {
            CallPhase::Active
        };
        if !direct {
            // Voice channel view: keep the active room anchored to the channel.
            self.active = Some((id, label.clone()));
        }
        let mut call = Call::new(id, label, phase, None, direct);
        call.group = group;
        call.camera_index = self.settings.camera.parse::<u32>().unwrap_or(u32::MAX);
        self.call = Some(call);
        if direct {
            self.command(Command::CallInvite {
                conversation_id: id,
            });
        } else {
            self.join(id);
        }
    }

    fn join_available_call(&mut self, id: i64, label: String, direct: bool) {
        if self.call.is_some() || !self.connected {
            return;
        }
        self.dialogs.clear();
        self.stop_recording = None;
        self.recording_since = None;
        self.controls
            .push_to_talk
            .store(self.settings.push_to_talk, Ordering::Relaxed);
        self.controls
            .noise
            .store(self.settings.noise_suppression, Ordering::Relaxed);
        self.controls.ptt_held.store(false, Ordering::Relaxed);
        let group = self.available_calls.get(&id).copied().unwrap_or(false);
        let mut call = Call::new(id, label, CallPhase::Active, None, direct);
        call.group = group;
        call.camera_index = self.settings.camera.parse::<u32>().unwrap_or(u32::MAX);
        self.call = Some(call);
        self.command(Command::CallJoin {
            conversation_id: id,
        });
        self.join(id);
    }

    fn incoming(&mut self, event: &CallEvent, direct: bool) -> Task<Ui> {
        if self.call.is_some() {
            return Task::none();
        }
        let room = event.voice_conversation_id.unwrap_or(event.conversation_id);
        if room == 0 {
            return Task::none();
        }
        self.stop_recording = None;
        self.recording_since = None;
        self.controls
            .push_to_talk
            .store(self.settings.push_to_talk, Ordering::Relaxed);
        self.controls
            .noise
            .store(self.settings.noise_suppression, Ordering::Relaxed);
        self.controls.ptt_held.store(false, Ordering::Relaxed);
        let label = if direct {
            event
                .caller_name
                .clone()
                .or(event.title.clone())
                .unwrap_or_default()
        } else {
            format!(
                "{} · {}",
                event.inviter_name.as_deref().unwrap_or(""),
                event.channel_name.as_deref().unwrap_or("")
            )
        };
        let mut call = Call::new(
            room,
            label.clone(),
            CallPhase::Incoming,
            (!direct).then(|| event.clone()),
            direct,
        );
        call.group = event.group;
        self.call = Some(call);
        let (stop, rx) = oneshot::channel();
        self.stop_ring = Some(stop);
        belka_media::play(RING.to_vec(), true, Some(rx));
        if direct && event.conversation_id > 0 && self.room() != Some(event.conversation_id) {
            // Open the caller's conversation so the incoming-call context is
            // visible behind the overlay, matching the web client.
            if event.server_id.is_none() {
                self.server = None;
                self.channels.clear();
                self.roles.clear();
            }
            let title = event
                .title
                .clone()
                .or_else(|| event.caller_name.clone())
                .or_else(|| {
                    self.conversations
                        .iter()
                        .find(|c| c.id == event.conversation_id)
                        .and_then(|c| c.name.clone())
                })
                .unwrap_or_else(|| label);
            return self.select(event.conversation_id, title);
        }
        Task::none()
    }

    fn answer(&mut self, accept: bool) -> Task<Ui> {
        let Some(call) = &mut self.call else {
            return Task::none();
        };
        if call.phase != CallPhase::Incoming {
            return Task::none();
        }
        let (id, invite) = (call.room, call.invite.clone());
        let invite_server = invite.as_ref().and_then(|invite| invite.server_id);
        let invite_channel = invite
            .as_ref()
            .and_then(|invite| invite.channel_name.clone())
            .unwrap_or_default();
        self.stop_ring = None;
        if accept {
            call.phase = CallPhase::Active;
        } else {
            self.stop_call();
        }
        if let (Some(invite), Some(online)) = (invite, &self.online) {
            let api = online.api.clone();
            let gen = self.generation;
            return Task::perform(
                async move {
                    belka_api::answer_voice_invite(&api, &invite, accept)
                        .await
                        .map_err(error)
                },
                move |result| {
                    if accept {
                        Ui::InviteAnswered(gen, id, invite_server, invite_channel.clone(), result)
                    } else {
                        Ui::InviteDeclined(gen, result)
                    }
                },
            );
        }
        if accept {
            self.command(Command::CallAccept {
                conversation_id: id,
            });
            self.join(id);
        } else {
            self.command(Command::CallDecline {
                conversation_id: id,
            });
        }
        Task::none()
    }

    fn join(&self, id: i64) {
        self.command(Command::VoiceJoin {
            conversation_id: id,
            audio_hq: true,
            muted: self.controls.muted.load(Ordering::Relaxed),
            deafened: self.controls.deafened.load(Ordering::Relaxed),
        });
    }

    fn update_controls(&self) {
        if let Some(call) = &self.call {
            if call.phase == CallPhase::Active {
                self.command(Command::VoiceControls {
                    conversation_id: call.room,
                    muted: self.controls.muted.load(Ordering::Relaxed),
                    deafened: self.controls.deafened.load(Ordering::Relaxed),
                });
            }
        }
    }

    fn hangup(&mut self) {
        let ended_direct = self
            .call
            .as_ref()
            .is_some_and(|call| call.phase == CallPhase::Active && call.direct);
        if let Some(call) = &self.call {
            let conversation_id = call.room;
            let command = match call.phase {
                CallPhase::Outgoing => Command::CallCancel { conversation_id },
                CallPhase::Incoming => Command::CallDecline { conversation_id },
                CallPhase::Active if call.direct => Command::CallEnd { conversation_id },
                CallPhase::Active => Command::VoiceLeave { conversation_id },
            };
            self.command(command);
        }
        self.stop_call();
        if ended_direct {
            self.set_call_notice("Call ended");
        }
    }

    fn stop_call(&mut self) {
        self.stop_rtc();
        self.controls.admin_muted.store(false, Ordering::Relaxed);
        self.controls.ptt_held.store(false, Ordering::Relaxed);
        self.controls.screen_audio.store(false, Ordering::Relaxed);
        self.call = None;
        self.stop_ring = None;
        self.stop_media = None;
        self.media_generation = self.media_generation.wrapping_add(1);
    }

    fn stop_rtc(&mut self) {
        self.rtc = None;
        if let Some(audio) = self.rtc_audio.take() {
            audio.abort();
        }
        if let Some(call) = &mut self.call {
            call.rtc_enabled = false;
            call.rtc_bridge = false;
            call.playback.clear_rtc();
        }
    }

    fn sync_rtc(&mut self) {
        let enabled = self.rtc_config.media_transport.as_deref() == Some("webrtc");
        if !enabled {
            self.stop_rtc();
            return;
        }
        let bridge = self.rtc_config.bridge_web_rtc_to_ws.unwrap_or(false);
        // Mixed web/Android/desktop calls use the same encrypted relay.
        // Do not race two microphone/playback paths in bridge mode.
        if bridge {
            self.stop_rtc();
            if let Some(call) = &mut self.call { call.rtc_bridge = true; }
            return;
        }
        if let Some(call) = &mut self.call {
            call.rtc_bridge = bridge;
        }
        if self.rtc.as_ref().is_some_and(|rtc| !rtc.is_closed()) {
            if let Some(call) = &mut self.call {
                call.rtc_enabled = true;
            }
            return;
        }
        let (Some(call), Some(control), Some(id)) = (&self.call, &self.ctl, self.mine()) else {
            return;
        };
        if call.phase != CallPhase::Active || self.stop_media.is_none() {
            return;
        }
        let (tx, rx) = mpsc::unbounded_channel();
        let (samples, mut audio) = mpsc::channel::<belka_webrtc::Frame>(128);
        let playback = call.playback.clone();
        let servers = self.rtc_config.ice_servers.clone();
        let room = call.room;
        let control = control.clone();
        let capture = call.rtc_capture.subscribe();
        let controls = self.controls.clone();
        let _ = tx.send(belka_webrtc::Input::Roster(call.rtc_users.clone()));
        if let Some(call) = &mut self.call {
            call.rtc_enabled = true;
            for signal in call.rtc_pending_signals.drain(..) {
                let _ = tx.send(belka_webrtc::Input::Signal(signal));
            }
        }
        self.rtc = Some(tx);
        self.rtc_audio = Some(tokio::spawn(async move {
            while let Some(frame) = audio.recv().await {
                playback.rtc(frame.peer, frame.received, frame.samples);
            }
        }));
        tokio::spawn(async move {
            let enabled = Arc::new(move || !controls.microphone_blocked())
                as Arc<dyn Fn() -> bool + Send + Sync>;
            let local = belka_webrtc::LocalAudio {
                samples: capture,
                enabled,
            };
            if let Err(error) =
                belka_webrtc::send_receive(room, id, servers, rx, control, samples, local).await
            {
                eprintln!("Belka RTC session failed: {error}");
            }
        });
    }

    fn relay(&mut self, roster: &VoiceRoster) -> Task<Ui> {
        let own = self.mine().unwrap_or(0);
        self.controls
            .set_screen_audio_device(self.settings.screen_audio.clone());
        self.controls
            .set_microphone_device(self.settings.microphone.clone());
        self.controls
            .set_output_device(self.settings.output_device.clone());
        self.audio_outputs = belka_media::output_devices();
        self.audio_inputs = belka_media::input_devices();
        let (Some(call), Some(online), Some(control)) = (&mut self.call, &self.online, &self.ctl)
        else {
            return Task::none();
        };
        if call.room != roster.conversation_id || call.phase != CallPhase::Active {
            return Task::none();
        }
        call.roster
            .retain(|user| roster.users.contains(&user.user_id));
        call.rtc_users = roster
            .users
            .iter()
            .copied()
            .filter(|id| *id != own)
            .collect();
        let resume_camera = call.camera_index;
        let resume_monitor = call.screen_monitor;
        call.resume_sources.extend(call.captures.keys().copied());
        let resume_sources: Vec<video::Source> = call.resume_sources.drain().collect();
        call.captures.clear();
        call.media_state_sent.clear();
        call.screen_watch_sent.clear();
        let (video_tx, video_rx) = mpsc::channel(4);
        call.video_tx = Some(video_tx);
        let active_recipients: Vec<i64> = roster.users.iter().copied().filter(|id| *id != own).collect();
        let (recipients, peers) = watch::channel(active_recipients);
        call.recipients = Some(recipients);
        self.media_generation = self.media_generation.wrapping_add(1);
        let (gen, media) = (self.generation, self.media_generation);
        let (tx, rx) = mpsc::channel(6);
        let (stop, ended) = oneshot::channel();
        self.stop_media = Some(stop);
        let relay = Relay {
            api: online.api.clone(),
            session: online.session.clone(),
            pins: online.pins.clone(),
            room: call.room,
            ticket: roster.media_ticket.clone(),
            controls: self.controls.clone(),
            control: control.clone(),
            playback: call.playback.clone(),
            video: video_rx,
            recipients: peers,
            output_device: self.settings.output_device.clone(),
            microphone: self.settings.microphone.clone(),
            screen_audio_device: self.settings.screen_audio.clone(),
            noise_suppression: self.settings.noise_suppression,
            rtc_audio: Some(call.rtc_capture.clone()),
        };
        tokio::spawn(relay.run(tx, ended));
        self.sync_rtc();
        let notice_task = Task::run(receiver_stream(rx), move |notice| {
            Ui::Relay(gen, media, notice)
        });
        if resume_sources.is_empty() {
            notice_task
        } else {
            let mut tasks = vec![notice_task];
            for source in resume_sources {
                tasks.push(self.spawn_capture(source, resume_camera, resume_monitor, true));
            }
            self.broadcast_media_state();
            Task::batch(tasks)
        }
    }

    fn capture_error_text(&self, source: video::Source, error: &str) -> String {
        let lower = error.to_lowercase();
        let key = match source {
            video::Source::Camera => {
                if lower.contains("timed out") {
                    "Could not enable camera"
                } else if lower.contains("permission")
                    || lower.contains("denied")
                    || lower.contains("declined")
                    || lower.contains("access")
                    || lower.contains("authorized")
                    || lower.contains("tcc")
                {
                    "Camera access was not granted"
                } else if lower.contains("no camera")
                    || lower.contains("no supported")
                    || lower.contains("not found")
                    || lower.contains("no device")
                {
                    "No camera is available"
                } else {
                    "Could not enable camera"
                }
            }
            video::Source::Screen => {
                if lower.contains("permission")
                    || lower.contains("denied")
                    || lower.contains("declined")
                    || lower.contains("access")
                    || lower.contains("authorized")
                    || lower.contains("tcc")
                    || lower.contains("screen recording")
                    || lower.contains("screen capture")
                {
                    "Screen capture access was not granted"
                } else {
                    "Could not enable screen sharing"
                }
            }
        };
        self.language.get(key).to_owned()
    }

    fn spawn_capture(
        &mut self,
        source: video::Source,
        camera_index: u32,
        monitor_id: u32,
        _replace: bool,
    ) -> Task<Ui> {
        let Some(tx) = self.call.as_ref().and_then(|call| call.video_tx.clone()) else {
            let text = self.language.get("Video is not ready yet").to_owned();
            if let Some(call) = &mut self.call {
                if source == video::Source::Screen {
                    call.screen_status = text;
                } else {
                    self.message_status = text;
                }
            } else {
                self.status = text;
            }
            return Task::none();
        };
        if let Some(call) = &mut self.call {
            if call.pending_captures.contains(&source) {
                return Task::none();
            }
            call.pending_captures.insert(source);
            if source == video::Source::Screen {
                call.screen_status.clear();
            }
        }
        self.capture_generation = self.capture_generation.wrapping_add(1);
        let sequence = self.capture_generation;
        let (end, rx) = oneshot::channel();
        let gen = self.generation;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    video::start_monitor(source, camera_index, monitor_id, tx, move |source| {
                        let _ = end.send(source);
                    })
                    .map_err(|error| error.to_string())
                    .map(|handle| {
                        (
                            Arc::new(Mutex::new(Some(handle))),
                            Arc::new(Mutex::new(Some(rx))),
                        )
                    })
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()))
            },
            move |result| Ui::CaptureReady(gen, sequence, source, result),
        )
    }

    fn capture(&mut self, source: video::Source) -> Task<Ui> {
        let own = self.mine();
        if let Some(call) = &mut self.call {
            if call.captures.contains_key(&source) || call.pending_captures.contains(&source) {
                call.captures.remove(&source);
                call.pending_captures.remove(&source);
                if let Some(user) = own {
                    let key = (user, source.wire_kind());
                    call.video.remove(&key);
                    call.zoom.remove(&key);
                }
                if source == video::Source::Screen {
                    self.controls.screen_audio.store(false, Ordering::Relaxed);
                    call.screen_status.clear();
                }
                self.broadcast_media_state();
                return Task::none();
            }
        }
        let Some((camera_index, monitor_id)) = self
            .call
            .as_ref()
            .map(|call| (call.camera_index, call.screen_monitor))
        else {
            return Task::none();
        };
        self.spawn_capture(source, camera_index, monitor_id, false)
    }

    fn replace_capture(&mut self, source: video::Source) -> Task<Ui> {
        let Some((camera_index, monitor_id)) = self
            .call
            .as_ref()
            .map(|call| (call.camera_index, call.screen_monitor))
        else {
            return Task::none();
        };
        self.spawn_capture(source, camera_index, monitor_id, true)
    }

    fn switch_camera(&mut self) -> Task<Ui> {
        let Some(call) = &mut self.call else {
            return Task::none();
        };
        if !call.captures.contains_key(&video::Source::Camera) {
            return Task::none();
        }
        let count = self.camera_devices.len() as u32;
        call.camera_index = if count > 1 {
            let current = if call.camera_index == u32::MAX {
                0
            } else {
                call.camera_index
            };
            (current + 1) % count
        } else {
            u32::MAX
        };
        let index = call.camera_index;
        self.settings.camera = if index == u32::MAX {
            String::new()
        } else {
            index.to_string()
        };
        self.save();
        self.replace_capture(video::Source::Camera)
    }

    fn broadcast_media_state(&mut self) {
        let Some(call) = &self.call else {
            return;
        };
        if call.phase != CallPhase::Active {
            return;
        }
        let room = call.room;
        let camera = call.captures.contains_key(&video::Source::Camera);
        let screen = call.captures.contains_key(&video::Source::Screen);
        let own = self.mine().unwrap_or(0);
        let targets: Vec<i64> = call
            .roster
            .iter()
            .filter(|user| user.user_id != own && !user.reconnecting)
            .map(|user| user.user_id)
            .collect();
        let mut sends = Vec::new();
        if let Some(call) = &mut self.call {
            for id in targets {
                if call.media_state_sent.get(&id).copied() == Some((camera, screen)) {
                    continue;
                }
                call.media_state_sent.insert(id, (camera, screen));
                sends.push(id);
            }
        }
        for id in sends {
            self.command(Command::VoiceSignal {
                conversation_id: room,
                target_user: id,
                signal: json!({ "type": "media", "camera": camera, "screen": screen }),
            });
        }
    }

    fn send_screen_watch(&mut self) {
        let Some(call) = &self.call else {
            return;
        };
        if call.phase != CallPhase::Active {
            return;
        }
        let room = call.room;
        let own = self.mine().unwrap_or(0);
        let focus = call.screen_focus;
        let targets: Vec<i64> = call
            .roster
            .iter()
            .filter(|user| user.user_id != own && !user.reconnecting)
            .map(|user| user.user_id)
            .collect();
        let mut sends = Vec::new();
        if let Some(call) = &mut self.call {
            for id in targets {
                let want = focus == Some(id);
                let had = call.screen_watch_sent.contains(&id);
                if want == had {
                    continue;
                }
                if want {
                    call.screen_watch_sent.insert(id);
                } else {
                    call.screen_watch_sent.remove(&id);
                }
                sends.push((id, want));
            }
        }
        for (id, enabled) in sends {
            self.command(Command::VoiceSignal {
                conversation_id: room,
                target_user: id,
                signal: json!({ "type": "screen_watch", "enabled": enabled }),
            });
        }
    }

    fn media_notice(&mut self, notice: Notice) -> Task<Ui> {
        let own = self.mine();
        let Some(call) = &mut self.call else {
            return Task::none();
        };
        match notice {
            Notice::Started { microphone, output } => {
                call.ready = true;
                call.attempts = 0;
                call.media_failed = false;
                if !output {
                    self.status = self.language.get("No audio output is available").into();
                } else if !microphone {
                    self.status = self
                        .language
                        .get("Microphone unavailable. Listening only.")
                        .into();
                }
            }
            Notice::Video {
                from,
                kind,
                width,
                height,
                rgba,
            } => {
                if own != Some(from)
                    || call
                        .captures
                        .keys()
                        .any(|source| source.wire_kind() == kind)
                {
                    call.video.insert(
                        (from, kind),
                        (
                            Instant::now(),
                            iced::widget::image::Handle::from_rgba(width, height, rgba),
                        ),
                    );
                }
            }
            Notice::Stopped | Notice::Failed(_) => {
                call.ready = false;
                call.resume_sources.extend(call.captures.keys().copied());
                call.captures.clear();
                call.video_tx = None;
                call.attempts += 1;
                let attempts = call.attempts;
                if let Notice::Failed(message) = notice {
                    self.status = message;
                }
                if attempts > 12 {
                    call.media_failed = true;
                    self.stop_rtc();
                    return Task::none();
                }
                self.stop_rtc();
                let delay = Duration::from_millis((300 * u64::from(attempts)).min(3000));
                let (gen, media) = (self.generation, self.media_generation);
                return Task::perform(tokio::time::sleep(delay), move |_| Ui::Rejoin(gen, media));
            }
        }
        Task::none()
    }

    fn load_preview(&self, code: String) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        let api = online.api.clone();
        let key = code.clone();
        Task::perform(
            async move {
                api.get::<belka_protocol::InvitePreview>(&format!("/invites/{code}"))
                    .await
                    .map_err(error)
            },
            move |result| Ui::PreviewLoaded(key.clone(), result),
        )
    }

    fn tick(&mut self) -> Task<Ui> {
        if self
            .call_notice
            .as_ref()
            .is_some_and(|(_, at)| at.elapsed() >= Duration::from_secs(3))
        {
            self.call_notice = None;
        }
        // Missed/ignored calls expire after 30 seconds, matching the web
        // client's incoming and outgoing timers.
        let expired = self.call.as_ref().and_then(|call| {
            (matches!(call.phase, CallPhase::Incoming | CallPhase::Outgoing)
                && call.started.elapsed() >= Duration::from_secs(30))
            .then_some((call.room, call.phase))
        });
        if let Some((room, phase)) = expired {
            if phase == CallPhase::Outgoing {
                self.command(Command::CallCancel {
                    conversation_id: room,
                });
                self.stop_call();
                self.set_call_notice("No answer");
            } else {
                self.command(Command::CallDecline {
                    conversation_id: room,
                });
                self.stop_call();
                self.set_call_notice("Missed call");
            }
        }
        self.anim = (self.anim + 0.1) % 1000.0;
        if !self.window_focused {
            self.controls.ptt_held.store(false, Ordering::Relaxed);
        }
        let own_for_camera = self.mine().unwrap_or(0);
        if let Some(call) = &mut self.call {
            let own = own_for_camera;
            let own_camera = call.captures.contains_key(&video::Source::Camera)
                || call.video.contains_key(&(own, 1));
            let remote_camera = call.remote_media.values().any(|(camera, _)| *camera)
                || call
                    .video
                    .keys()
                    .any(|(user, kind)| *kind == 1 && *user != own);
            if !own_camera && !remote_camera {
                call.show_camera_grid = false;
                if call.camera_focus.is_some() {
                    call.camera_focus = None;
                }
            }
        }
        if self
            .recording_since
            .is_some_and(|started| started.elapsed() >= Duration::from_secs(30))
        {
            self.recording_since = None;
        }
        if self.uploading {
            self.upload_progress = (self.upload_progress + 0.07).min(0.95);
        }
        if self.status != self.status_seen {
            let now = Instant::now();
            self.status_seen = self.status.clone();
            self.status_at = now;
            if !self.status.is_empty() {
                self.toasts
                    .push((self.status.clone(), now, self.status_error));
                if self.toasts.len() > 6 {
                    let drain = self.toasts.len() - 6;
                    self.toasts.drain(..drain);
                }
            }
        } else if !self.status.is_empty() && self.status_at.elapsed() >= Duration::from_secs(3) {
            self.status.clear();
            self.status_seen.clear();
        }
        self.toasts
            .retain(|(_, at, _)| at.elapsed() < Duration::from_secs(3));
        if self
            .settings_status_at
            .is_some_and(|at| at.elapsed() >= Duration::from_millis(1800))
        {
            self.settings_status.clear();
            self.settings_status_at = None;
        }
        if self
            .highlight_since
            .is_some_and(|started| started.elapsed() >= Duration::from_millis(1500))
        {
            self.highlight = None;
            self.highlight_since = None;
        }
        if self
            .history_reset_at
            .is_some_and(|started| started.elapsed() >= Duration::from_secs(3))
        {
            self.history_reset_at = None;
        }
        if self
            .admin_update_notice
            .as_ref()
            .is_some_and(|(_, at)| at.elapsed() >= Duration::from_secs(10))
        {
            self.admin_update_notice = None;
        }
        let clicks: Vec<i64> = NOTIFICATION_CLICKS
            .lock()
            .map(|mut queue| queue.drain(..).collect())
            .unwrap_or_default();
        let mut task = self.watch_node();
        for id in clicks {
            let label = self
                .conversations
                .iter()
                .find(|conversation| conversation.id == id)
                .and_then(|conversation| conversation.name.clone())
                .unwrap_or_else(|| self.language.get("Conversation").to_owned());
            task = Task::batch([task, self.select(id, label)]);
        }
        task
    }

    fn load_patch_notes(&self) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        let api = online.api.clone();
        let gen = self.generation;
        Task::perform(
            async move {
                api.get::<Vec<belka_protocol::PatchNote>>("/patch-notes")
                    .await
                    .map_err(error)
            },
            move |result| Ui::PatchNotesLoaded(gen, result),
        )
    }

    fn load_public_servers(&self) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        let api = online.api.clone();
        let gen = self.generation;
        Task::perform(
            async move {
                api.get::<Vec<belka_protocol::PublicServer>>("/public-servers")
                    .await
                    .map_err(error)
            },
            move |result| Ui::PublicServersLoaded(gen, result),
        )
    }

    fn load_donation(&self) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        let api = online.api.clone();
        let gen = self.generation;
        Task::perform(
            async move {
                api.get::<belka_protocol::DonationInfo>("/donation")
                    .await
                    .map_err(error)
            },
            move |result| Ui::DonationLoaded(gen, result),
        )
    }

    fn load_workshop_info(&self) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        let api = online.api.clone();
        let gen = self.generation;
        Task::perform(
            async move {
                api.get::<belka_protocol::AndroidUpdateInfo>("/updates/android")
                    .await
                    .map_err(error)
            },
            move |result| Ui::WorkshopInfoLoaded(gen, result),
        )
    }

    fn load_badge_requests(&self) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        let api = online.api.clone();
        let gen = self.generation;
        Task::perform(
            async move {
                api.get::<Vec<Value>>("/badge/requests")
                    .await
                    .map_err(error)
            },
            move |result| Ui::BadgeRequestsLoaded(gen, result),
        )
    }

    fn delete_account(&mut self) -> Task<Ui> {
        if !matches!(self.dialogs.last(), Some(Dialog::DeleteAccount)) {
            return Task::none();
        }
        if self.delete_password.is_empty() {
            self.status = self.language.get("Enter your account password").into();
            return Task::none();
        }
        let totp_enabled = self
            .lists
            .profile
            .as_ref()
            .is_some_and(|profile| profile.totp_enabled);
        if totp_enabled
            && (self.delete_totp.len() != 6
                || !self.delete_totp.bytes().all(|byte| byte.is_ascii_digit()))
        {
            self.status = self.language.get("Enter your two-factor code").into();
            return Task::none();
        }
        self.account_deleting = true;
        self.action(Action::DeleteAccount)
    }
}

#[cfg(test)]
mod startup_tests {
    use super::*;

    #[test]
    fn effective_presence_never_marks_offline_users_online() {
        assert_eq!(effective_presence(false, "online"), "offline");
        assert_eq!(effective_presence(false, "dnd"), "offline");
        assert_eq!(effective_presence(false, "invisible"), "offline");
        assert_eq!(effective_presence(true, "online"), "online");
        assert_eq!(effective_presence(true, "dnd"), "dnd");
        assert_eq!(effective_presence(true, "invisible"), "offline");
        assert_eq!(effective_presence(true, ""), "online");
    }

    #[test]
    fn modal_stack_closes_only_the_top_window() {
        let (mut app, _) = App::with_store(None);
        let _ = app.update(Ui::OpenDialog(Dialog::ReactionPicker(7)));
        let _ = app.update(Ui::OpenDialog(Dialog::MessageActions(7)));
        assert_eq!(app.dialogs.len(), 2);
        let _ = app.update(Ui::Close);
        assert_eq!(app.dialogs.len(), 1);
        assert!(matches!(
            app.dialogs.last(),
            Some(Dialog::ReactionPicker(7))
        ));
        let _ = app.update(Ui::Close);
        assert!(app.dialogs.is_empty());
    }

    #[test]
    fn canceled_preparation_cannot_commit_a_stale_route() {
        let (mut app, _) = App::with_store(None);
        assert!(matches!(app.startup, Startup::Choose));
        let _task = app.update(Ui::Network(Network::Ygg));
        let generation = app.generation;
        let target = app.target.clone().unwrap();
        assert!(matches!(app.startup, Startup::Preparing(..)));
        let _ = app.update(Ui::CancelConnection);
        let api = Api::new(&target.endpoint, Network::Ygg, "", &[]).unwrap();
        let prepared = Prepared {
            api,
            ca: Arc::default(),
            node: None,
        };
        let _ = app.update(Ui::Prepared(generation, target, Ok(prepared)));
        assert!(matches!(app.startup, Startup::Choose));
        assert!(app.settings.last_good(Network::Ygg).is_none());
        assert!(app.prepared.is_none());
    }

    #[test]
    fn applying_a_route_is_blocked_by_incoming_outgoing_and_active_calls() {
        let (mut app, _) = App::with_store(None);
        app.picker = Some(Settings::default());
        for phase in [CallPhase::Incoming, CallPhase::Outgoing, CallPhase::Active] {
            app.call = Some(Call::new(7, "Test".into(), phase, None, true));
            let _ = app.update(Ui::Instance(
                Network::Clear,
                belka_protocol::CLEARNET.into(),
            ));
            assert!(app.call.is_some());
            assert!(app.picker.is_some());
            assert!(matches!(app.startup, Startup::Choose));
            let _ = app.update(Ui::SwitchNetwork);
            assert!(app.dialogs.is_empty());
        }
    }

    #[test]
    fn first_network_choice_opens_the_server_picker_after_transport_is_ready() {
        let (mut app, _) = App::with_store(None);
        let _ = app.update(Ui::Network(Network::Clear));
        let generation = app.generation;
        let target = app.target.clone().unwrap();
        let api = Api::new(&target.endpoint, Network::Clear, "", &[]).unwrap();
        let prepared = Prepared {
            api,
            ca: Arc::default(),
            node: None,
        };
        let _ = app.update(Ui::Prepared(generation, target, Ok(prepared)));
        assert!(matches!(app.startup, Startup::Ready));
        assert!(app.picker.is_some());
        assert!(app.connection_ready());
        assert!(!app.open_picker_after_prepare);
        assert_eq!(app.settings.network, Network::Clear);
    }
}

fn set_role_permission(permissions: &mut ServerPermissions, key: &str) {
    match key {
        "manage_server" => permissions.manage_server = !permissions.manage_server,
        "manage_roles" => permissions.manage_roles = !permissions.manage_roles,
        "manage_channels" => permissions.manage_channels = !permissions.manage_channels,
        "invite" => permissions.invite = !permissions.invite,
        "kick" => permissions.kick = !permissions.kick,
        "ban" => permissions.ban = !permissions.ban,
        "send_messages" => permissions.send_messages = !permissions.send_messages,
        "join_voice" => permissions.join_voice = !permissions.join_voice,
        _ => {}
    }
}

impl Call {
    pub fn video_ready(&self) -> bool {
        self.video_tx.is_some()
    }

    fn new(
        room: i64,
        label: String,
        phase: CallPhase,
        invite: Option<CallEvent>,
        direct: bool,
    ) -> Self {
        Self {
            room,
            label,
            phase,
            invite,
            direct,
            ready: false,
            roster: vec![],
            group: false,
            speaking: HashSet::new(),
            video: BTreeMap::new(),
            zoom: HashSet::new(),
            hover_tile: None,
            screen_focus: None,
            camera_focus: None,
            show_camera_grid: false,
            panel_hovered: false,
            panel_focus: false,
            screen_monitor: u32::MAX,
            playback: belka_media::Playback::default(),
            rtc_users: Vec::new(),
            rtc_pending_signals: Vec::new(),
            media_state_sent: HashMap::new(),
            screen_watch_sent: HashSet::new(),
            admin_muted: false,
            camera_index: 0,
            captures: HashMap::new(),
            resume_sources: HashSet::new(),
            video_tx: None,
            recipients: None,
            attempts: 0,
            media_failed: false,
            pending_captures: HashSet::new(),
            remote_media: HashMap::new(),
            remote_screen_watch: HashSet::new(),
            screen_status: String::new(),
            started: Instant::now(),
            rtc_enabled: false,
            rtc_bridge: false,
            rtc_capture: broadcast::channel(8).0,
        }
    }
}
