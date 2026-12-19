use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::PathBuf,
    sync::{atomic::Ordering, Arc},
    time::{Duration, Instant},
};

use belka_api::{post_empty, Api, Link, Update};
use belka_crypto::{Pins, Session};
use belka_media::{video, Controls, Notice, Relay};
use belka_protocol::{
    CallEvent, Channel, Command, Conversation, Event, Friend, Instance, Instances, Invitation,
    Member, Message, Network, Presence, Profile, Reply, ReplyMessage, RtcConfig, Server,
    UpdateCheck, VoiceMessage, VoiceRoster,
};
use iced::{event, keyboard, widget::scrollable, window, Subscription, Task};
use serde_json::{json, Value};
use tokio::sync::{mpsc, oneshot, watch};
use zeroize::Zeroizing;

use crate::{
    store::{self, InstancePins, Settings, Store},
    text::Language,
};

const RING: &[u8] = include_bytes!("../../../assets/ring.ogg");
const NOTIFICATION: &[u8] = include_bytes!("../../../assets/notif.ogg");

pub struct Online {
    api: Api,
    session: Arc<Session>,
    pins: Arc<dyn Pins>,
    _node: Option<tokio::process::Child>,
    saved: bool,
}

#[derive(Clone)]
pub struct ChatMessage {
    pub wire: Message,
    pub body: String,
    pub reply: Option<Reply>,
    pub voice: Option<VoiceMessage>,
    pub file: Option<(String, String)>,
    pub error: bool,
}

impl ChatMessage {
    fn new(wire: Message, online: &Online) -> Self {
        let result = online.session.decrypt(online.pins.as_ref(), &wire);
        let error = result.is_err();
        let mut body = result.unwrap_or_else(|e| e.to_string());
        let reply = serde_json::from_str::<ReplyMessage>(&body)
            .ok()
            .map(|message| {
                body = message.text;
                message.belka_reply_v1
            });
        let voice = serde_json::from_str::<VoiceMessage>(&body).ok();
        let file = body
            .strip_prefix("📎 Файл: ")
            .and_then(|s| s.split_once('\n'))
            .filter(|(_, url)| safe_link(url))
            .map(|(name, url)| (name.to_owned(), url.to_owned()));
        Self {
            wire,
            body,
            reply,
            voice,
            file,
            error,
        }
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
    pub ready: bool,
    pub roster: Vec<belka_protocol::VoiceUser>,
    pub speaking: HashSet<i64>,
    pub video: BTreeMap<(i64, u8), (Instant, iced::widget::image::Handle)>,
    pub zoom: Option<(i64, u8)>,
    pub playback: belka_media::Playback,
    rtc_users: Vec<i64>,
    pub captures: HashMap<video::Source, (u64, video::CaptureHandle)>,
    video_tx: Option<mpsc::Sender<video::Capture>>,
    recipients: Option<watch::Sender<Vec<i64>>>,
    attempts: u8,
}

#[derive(Clone)]
pub enum Field {
    Endpoint,
    Proxy,
    Username,
    Password,
    Totp,
    Draft,
    Search,
    Nickname,
    Name,
    Invite,
    GroupUser,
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
    SetPresence(&'static str),
    Nickname,
    Reaction(i64, String),
    DeleteMessage(i64),
    InstallUpdate,
    InviteToVoice(String),
    InviteToGroup(i64),
    CreateChannel(i64, &'static str),
    DeleteChannel(i64, i64),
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
    Remember(bool),
    Authenticated(u64, Result<Arc<Online>, AuthFailure>),
    Logout,
    Panel(Panel),
    Network(Network),
    Instance(Network, String),
    Discover,
    Discovered(Arc<Vec<Instances>>),
    ChooseCa,
    ChosenCa(Option<PathBuf>),
    ClearCa,
    Theme(u8),
    Square(bool),
    Mute(bool),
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
    Loaded(
        u64,
        u64,
        i64,
        bool,
        Result<(Vec<ChatMessage>, Vec<Member>), String>,
    ),
    More,
    Send,
    SentDraft(u64, i64, String, Option<i64>, Result<(), String>),
    MuteTime(u64, u64),
    Read(u64),
    Ws(u64, u64, Arc<Update>),
    Alternate(u64, u64, Option<Arc<Online>>),
    Run(Action),
    Finished(u64, Result<Option<(i64, String)>, String>),
    Search,
    Found(u64, String, Result<Vec<Profile>, String>),
    Roster,
    Profile(i64),
    ProfileLoaded(u64, i64, Result<Profile, String>),
    Close,
    Focus(bool),
    Reply(Reply),
    Unreply,
    Jump(i64),
    Attach,
    Upload,
    Uploaded(u64, i64, Result<Option<String>, String>),
    Link(String),
    PlayVoice(i64),
    RecordVoice,
    StartRecording,
    FinishRecording(bool),
    VoiceSent(u64, u64, i64, Result<bool, String>),
    VoiceClip(u64, u64, i64, Result<Vec<u8>, String>),
    VoicePlayed(u64, u64, i64),
    CheckUpdate,
    Checked(u64, Result<UpdateCheck, String>),
    TotpSettings,
    GroupInvite(i64),
    ConfigureTotp(TotpAction),
    TotpConfigured(u64, Result<Option<Zeroizing<String>>, String>),
    Confirm(Action),
    Keys,
    GetKeys(u64, i64, Result<Vec<(String, String)>, String>),
    StartCall(i64, String, bool),
    Answer(bool),
    InviteAnswered(u64, i64, Result<(), String>),
    InviteDeclined(u64, Result<(), String>),
    Hangup,
    Mic,
    Deafen,
    Zoom((i64, u8)),
    Capture(video::Source),
    CaptureEnded(u64, video::Source),
    ExpireVideo,
    Relay(u64, u64, Notice),
    Rejoin(u64, u64),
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
    Other(String),
}

#[derive(Default)]
pub struct Lists {
    pub profile: Option<Profile>,
    pub friends: Vec<Friend>,
    pub requests: Vec<Invitation>,
    pub rooms: Vec<Invitation>,
    pub servers: Vec<Server>,
    pub calls: Vec<CallEvent>,
}

#[derive(Clone)]
pub enum Dialog {
    Attach,
    RecordVoice,
    InviteGroup(i64),
    Totp {
        enabled: bool,
        secret: Option<Zeroizing<String>>,
    },
    Confirm(Action),
    Keys(Vec<(String, String)>),
}

pub struct App {
    pub settings: Settings,
    pub language: Language,
    pub panel: Panel,
    pub username: String,
    pub password: Zeroizing<String>,
    pub totp: Zeroizing<String>,
    pub needs_totp: bool,
    pub totp_busy: bool,
    pub busy: bool,
    pub status: String,
    pub connected: bool,
    pub online: Option<Arc<Online>>,
    pub instances: Vec<(Network, Instance)>,
    pub conversations: Vec<Conversation>,
    pub lists: Arc<Lists>,
    pub channels: Vec<Channel>,
    pub server: Option<i64>,
    pub active: Option<(i64, String)>,
    pub messages: Vec<ChatMessage>,
    pub members: Vec<Member>,
    pub presence: HashMap<i64, Presence>,
    pub show_roster: bool,
    pub show_profile: Option<Profile>,
    pub draft: String,
    pub reply: Option<Reply>,
    pub highlight: Option<i64>,
    pub search: String,
    pub found: Vec<Profile>,
    pub nickname: String,
    pub name: String,
    pub invite: String,
    pub group_user: String,
    pub dialog: Option<Dialog>,
    pub message_limit: usize,
    rtc_config: RtcConfig,
    pub mute_until: Option<Instant>,
    pub playing: Option<i64>,
    pub recording_since: Option<Instant>,
    pub check: Option<UpdateCheck>,
    pub call: Option<Call>,
    pub controls: Arc<Controls>,
    store: Option<Arc<Store>>,
    generation: u64,
    socket_generation: u64,
    alternate_pending: bool,
    last_alternate: Option<Instant>,
    revision: u64,
    list_revision: u64,
    media_generation: u64,
    capture_generation: u64,
    loading: bool,
    sending: bool,
    window_focused: bool,
    last_notice: Option<Instant>,
    last_send: Option<Instant>,
    profile_requested: Option<i64>,
    ctl: Option<mpsc::Sender<Command>>,
    stop_media: Option<oneshot::Sender<()>>,
    stop_sound: Option<oneshot::Sender<()>>,
    stop_recording: Option<oneshot::Sender<bool>>,
    recording_sequence: u64,
    playback_sequence: u64,
    stop_ring: Option<oneshot::Sender<()>>,
    rtc: Option<mpsc::Sender<belka_webrtc::Input>>,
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
    let saved = tokio::task::spawn_blocking(move || store::stored_session(network, &origin, &user))
        .await
        .ok()??;
    api.clone()
        .resume(&saved, username, password.clone())
        .await
        .ok()
}

async fn forget_saved(network: Network, online: Arc<Online>) {
    if online.saved {
        let _ = tokio::task::spawn_blocking(move || {
            store::forget_session(
                network,
                online.api.origin(),
                &online.session.username,
                Some(&online.api),
            );
        })
        .await;
    }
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

fn safe_link(text: &str) -> bool {
    url::Url::parse(text).is_ok_and(|url| {
        url.scheme() == "https"
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none()
    })
}

impl App {
    pub fn new() -> (Self, Task<Ui>) {
        let store = Store::open().ok().map(Arc::new);
        let mut settings = store
            .as_ref()
            .and_then(|s| s.settings())
            .unwrap_or_default();
        if let Some(store) = &store {
            store.route(&mut settings);
        }
        let language = Language::from_code(&settings.language);
        let mut app = Self {
            settings,
            language,
            panel: Panel::Chat,
            username: String::new(),
            password: Zeroizing::default(),
            totp: Zeroizing::default(),
            needs_totp: false,
            totp_busy: false,
            busy: false,
            status: String::new(),
            connected: false,
            online: None,
            instances: vec![],
            conversations: vec![],
            lists: Arc::default(),
            channels: vec![],
            server: None,
            active: None,
            messages: vec![],
            members: vec![],
            presence: HashMap::new(),
            show_roster: false,
            show_profile: None,
            draft: String::new(),
            reply: None,
            highlight: None,
            search: String::new(),
            found: vec![],
            nickname: String::new(),
            name: String::new(),
            invite: String::new(),
            group_user: String::new(),
            dialog: None,
            message_limit: 5000,
            rtc_config: RtcConfig::default(),
            playing: None,
            recording_since: None,
            check: None,
            call: None,
            controls: Arc::default(),
            mute_until: None,
            store,
            generation: 0,
            socket_generation: 0,
            alternate_pending: false,
            last_alternate: None,
            revision: 0,
            list_revision: 0,
            media_generation: 0,
            capture_generation: 0,
            loading: false,
            sending: false,
            window_focused: true,
            last_notice: None,
            last_send: None,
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
        let initial: Instances =
            serde_json::from_str(include_str!("../../../assets/instances.json"))
                .unwrap_or_default();
        app.merge_instances(&initial);
        if let Some(local) = store::directory()
            .and_then(|p| std::fs::read(p.join("instances.json")).ok())
            .and_then(|bytes| serde_json::from_slice::<Instances>(&bytes).ok())
        {
            app.merge_instances(&local);
        }
        (app, Task::none())
    }

    pub fn mine(&self) -> Option<i64> {
        self.online.as_ref().map(|online| online.session.id)
    }

    pub fn fingerprint(&self) -> Option<String> {
        belka_crypto::fingerprint(&self.online.as_ref()?.session.public_key).ok()
    }

    pub fn subscription(&self) -> Subscription<Ui> {
        let events = event::listen_with(|event, handled, _| match event {
            iced::Event::Window(window::Event::Focused) => Some(Ui::Focus(true)),
            iced::Event::Window(window::Event::Unfocused) => Some(Ui::Focus(false)),
            iced::Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Escape),
                ..
            }) if handled == event::Status::Ignored => Some(Ui::Close),
            _ => None,
        });
        if self
            .call
            .as_ref()
            .is_some_and(|call| call.phase == CallPhase::Active)
        {
            Subscription::batch([
                events,
                iced::time::every(Duration::from_secs(15)).map(|_| Ui::GetConfig),
                iced::time::every(Duration::from_secs(1)).map(|_| Ui::ExpireVideo),
            ])
        } else if self.recording_since.is_some() {
            Subscription::batch([
                events,
                iced::time::every(Duration::from_secs(1)).map(|_| Ui::Noop),
            ])
        } else {
            events
        }
    }

    pub fn update(&mut self, message: Ui) -> Task<Ui> {
        match message {
            Ui::Field(field, value) => match field {
                Field::Endpoint if self.online.is_none() => {
                    self.save();
                    self.settings.endpoint = value;
                    if let Some(store) = &self.store {
                        store.route(&mut self.settings);
                    }
                }
                Field::Proxy => self.settings.proxy = value,
                Field::Username => self.username = value,
                Field::Password => self.password = Zeroizing::new(value),
                Field::Totp => self.totp = Zeroizing::new(value),
                Field::Draft => self.draft = value,
                Field::Search => self.search = value,
                Field::Nickname => self.nickname = value,
                Field::Name => self.name = value,
                Field::Invite => self.invite = value,
                Field::GroupUser => self.group_user = value,
                _ => {}
            },
            Ui::Authenticate(register) => return self.authenticate(register),
            Ui::Remember(enabled) => {
                self.settings.remember = enabled;
                self.save();
                if !enabled && !self.username.trim().is_empty() {
                    let (origin, network, user) = (
                        self.settings.endpoint.clone(),
                        self.settings.network,
                        self.username.trim().to_owned(),
                    );
                    return Task::perform(
                        async move {
                            let _ = tokio::task::spawn_blocking(move || {
                                store::forget_session(network, &origin, &user, None)
                            })
                            .await;
                        },
                        |_| Ui::Noop,
                    );
                }
            }
            Ui::Authenticated(gen, result) if gen == self.generation => {
                return self.authenticated(result)
            }
            Ui::Logout => {
                let old = self.online.clone();
                let network = self.settings.network;
                self.reset();
                if let Some(online) = old {
                    return Task::perform(
                        async move {
                            let _ = post_empty(&online.api, "/logout").await;
                            forget_saved(network, online).await;
                        },
                        |_| Ui::Noop,
                    );
                }
            }
            Ui::Panel(panel) => {
                self.status.clear();
                self.panel = panel;
                if panel == Panel::Instances {
                    return self.update(Ui::Discover);
                }
            }
            Ui::Network(network) if self.online.is_none() && !self.busy => {
                self.save();
                self.settings.network = network;
                if let Some(store) = &self.store {
                    store.route(&mut self.settings);
                }
            }
            Ui::Instance(network, url) if self.online.is_none() && !self.busy => {
                self.save();
                self.settings.endpoint = url;
                self.settings.network = network;
                if let Some(store) = &self.store {
                    store.route(&mut self.settings);
                }
                self.save();
            }
            Ui::Discover => {
                let api =
                    self.online.as_ref().map(|o| o.api.clone()).or_else(|| {
                        Api::new(belka_protocol::CLEARNET, Network::Clear, "", &[]).ok()
                    });
                if let Some(api) = api {
                    return Task::perform(
                        async move { Arc::new(belka_api::discover(&api).await) },
                        Ui::Discovered,
                    );
                }
            }
            Ui::Discovered(lists) => lists.iter().for_each(|list| self.merge_instances(list)),
            Ui::ChooseCa => {
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .add_filter("PEM", &["pem", "crt"])
                            .pick_file()
                            .await
                            .map(|file| file.path().to_owned())
                    },
                    Ui::ChosenCa,
                )
            }
            Ui::ChosenCa(Some(path)) => {
                self.settings.ca = path;
                self.save();
            }
            Ui::ClearCa => {
                self.settings.ca.clear();
                self.save();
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
            Ui::Autoplay(autoplay) => {
                self.settings.autoplay = autoplay;
                self.save();
            }
            Ui::Language(language) => {
                self.settings.language = language.to_owned();
                self.language = Language::from_code(language);
                self.save();
            }
            Ui::Select(id, label) => return self.select(id, label),
            Ui::Home => {
                self.server = None;
                self.channels.clear();
                self.clear_chat();
            }
            Ui::Server(id) => {
                self.server = Some(id);
                self.channels.clear();
                self.clear_chat();
                return self.load_channels(id);
            }
            Ui::Channels(gen, id, result) if gen == self.generation && self.server == Some(id) => {
                match result {
                    Ok(channels) => self.channels = channels,
                    Err(e) => self.status = e,
                }
            }
            Ui::Latest(gen, rev, result) if gen == self.generation && rev == self.list_revision => {
                match result {
                    Ok(items) => self.conversations = items,
                    Err(e) => self.status = e,
                }
            }
            Ui::Lists(gen, lists) if gen == self.generation => {
                if let Some(profile) = &lists.profile {
                    self.presence.entry(profile.id).or_insert(Presence {
                        user_id: profile.id,
                        online: true,
                        status: profile.presence_status.clone(),
                        raw_status: Some(profile.presence_status.clone()),
                    });
                }
                let invite = (self.call.is_none())
                    .then(|| lists.calls.first().cloned())
                    .flatten();
                self.lists = lists;
                if let Some(invite) = invite {
                    self.incoming(&invite, false);
                }
            }
            Ui::GetConfig => return self.get_config(),
            Ui::Configure(gen, Some(config)) if gen == self.generation => {
                self.message_limit = config.message_limit.unwrap_or(5000);
                self.rtc_config = config;
                self.sync_rtc();
            }
            Ui::Loaded(gen, rev, id, older, result)
                if gen == self.generation && rev == self.revision && self.room() == Some(id) =>
            {
                self.loading = false;
                match result {
                    Ok((messages, members)) => {
                        if !older {
                            self.members = members;
                        }
                        for item in messages {
                            self.insert_message(item);
                        }
                        return if older {
                            Task::none()
                        } else {
                            scrollable::snap_to(message_scroll(), scrollable::RelativeOffset::END)
                        };
                    }
                    Err(e) => self.status = e,
                }
            }
            Ui::More => {
                if let Some(id) = self.room() {
                    return self.load_chat(id, true);
                }
            }
            Ui::Send => return self.send(),
            Ui::SentDraft(gen, id, draft, reply, result) if gen == self.generation => {
                self.sending = false;
                if let Err(e) = result {
                    self.status = e;
                    return self.mute_time();
                }
                if self.room() == Some(id) {
                    if self.draft == draft && self.reply.as_ref().map(|r| r.id) == reply {
                        self.draft.clear();
                        self.reply = None;
                    }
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
                if let Some(online) = candidate.filter(|_| !self.connected) {
                    self.online = Some(online.clone());
                    return self.start_control(online.api.clone());
                }
            }
            Ui::Run(action) => return self.action(action),
            Ui::Finished(gen, result) if gen == self.generation => match result {
                Ok(Some((id, title))) => {
                    return Task::batch([self.select(id, title), self.refresh()])
                }
                Ok(None) => {
                    return Task::batch([
                        self.refresh(),
                        self.directory(),
                        self.server
                            .map_or_else(Task::none, |id| self.load_channels(id)),
                    ])
                }
                Err(e) => self.status = e,
            },
            Ui::Search => return self.search(),
            Ui::Found(gen, query, result)
                if gen == self.generation && self.search.trim() == query =>
            {
                match result {
                    Ok(found) => self.found = found,
                    Err(e) => self.status = e,
                }
            }
            Ui::Roster => self.show_roster = !self.show_roster,
            Ui::Profile(id) => {
                if let Some(online) = &self.online {
                    self.profile_requested = Some(id);
                    let api = online.api.clone();
                    let gen = self.generation;
                    return Task::perform(
                        async move {
                            api.get(&format!("/users/{id}/profile"))
                                .await
                                .map_err(error)
                        },
                        move |result| Ui::ProfileLoaded(gen, id, result),
                    );
                }
            }
            Ui::ProfileLoaded(gen, id, result)
                if gen == self.generation && self.profile_requested == Some(id) =>
            {
                match result {
                    Ok(profile) => self.show_profile = Some(profile),
                    Err(e) => self.status = e,
                }
            }
            Ui::Close => {
                if matches!(self.dialog, Some(Dialog::Totp { .. })) {
                    self.password = Zeroizing::default();
                    self.totp = Zeroizing::default();
                }
                let dismissed = self.dialog.take().is_some() || self.show_profile.take().is_some();
                self.profile_requested = None;
                if !dismissed && self.panel == Panel::Settings {
                    self.panel = Panel::Chat;
                }
            }
            Ui::Focus(focused) => {
                self.window_focused = focused;
                if focused {
                    return self.mark_read();
                }
            }
            Ui::Reply(reply) => self.reply = Some(reply),
            Ui::Unreply => self.reply = None,
            Ui::Jump(id) => {
                self.highlight = Some(id);
                if let Some(index) = self.messages.iter().position(|m| m.wire.id == id) {
                    let y = index as f32 / self.messages.len().saturating_sub(1).max(1) as f32;
                    return scrollable::snap_to(
                        message_scroll(),
                        scrollable::RelativeOffset { x: 0.0, y },
                    );
                }
                return self.update(Ui::More);
            }
            Ui::Attach => self.dialog = Some(Dialog::Attach),
            Ui::Upload => return self.upload(),
            Ui::Uploaded(gen, id, result) if gen == self.generation && self.room() == Some(id) => {
                match result {
                    Ok(Some(text)) => {
                        self.draft = text;
                        return self.send();
                    }
                    Ok(None) => {}
                    Err(e) => self.status = e,
                }
            }
            Ui::Link(url) if safe_link(&url) => {
                if open::that_detached(url).is_err() {
                    self.status = "Could not open the link".into();
                }
            }
            Ui::PlayVoice(id) => return self.voice_clip(id),
            Ui::RecordVoice if self.can_record_voice() => self.dialog = Some(Dialog::RecordVoice),
            Ui::StartRecording => return self.record_voice(),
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
                    && self.playing == Some(id) =>
            {
                match result {
                    Ok(bytes) => {
                        let (stop, rx) = oneshot::channel();
                        self.stop_sound = Some(stop);
                        let api = self.online.as_ref().map(|online| online.api.clone());
                        return Task::perform(
                            async move {
                                if belka_media::play_until_end(bytes, rx).await {
                                    if let Some(api) = api {
                                        let _ = post_empty(
                                            &api,
                                            &format!("/voice-messages/{id}/listened"),
                                        )
                                        .await;
                                    }
                                }
                            },
                            move |_| Ui::VoicePlayed(gen, sequence, id),
                        );
                    }
                    Err(e) => {
                        self.playing = None;
                        if !e.is_empty() {
                            self.status = e;
                        }
                    }
                }
            }
            Ui::VoicePlayed(gen, sequence, id)
                if gen == self.generation
                    && sequence == self.playback_sequence
                    && self.playing == Some(id) =>
            {
                self.playing = None;
                self.stop_sound = None;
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
                self.password = Zeroizing::default();
                self.totp = Zeroizing::default();
                self.dialog = Some(Dialog::Totp {
                    enabled: profile.totp_enabled,
                    secret: None,
                });
            }
            Ui::GroupInvite(room) if self.room() == Some(room) => {
                self.group_user.clear();
                self.dialog = Some(Dialog::InviteGroup(room));
            }
            Ui::ConfigureTotp(action) => return self.configure_totp(action),
            Ui::TotpConfigured(gen, result) if gen == self.generation => {
                self.totp_busy = false;
                match result {
                    Ok(Some(value)) => {
                        if let Some(Dialog::Totp { secret, .. }) = &mut self.dialog {
                            *secret = Some(value);
                        }
                    }
                    Ok(None) => {
                        let previous = self.online.clone();
                        let network = self.settings.network;
                        self.reset();
                        self.status = self.language.get("Two-factor settings updated. Log in again with a fresh code if needed.").into();
                        if let Some(online) = previous {
                            return Task::perform(forget_saved(network, online), |_| Ui::Noop);
                        }
                    }
                    Err(error) if matches!(self.dialog, Some(Dialog::Totp { .. })) => {
                        self.status = error
                    }
                    _ => {}
                }
            }
            Ui::Confirm(action) => self.dialog = Some(Dialog::Confirm(action)),
            Ui::Keys => return self.keys(),
            Ui::GetKeys(gen, id, result) if gen == self.generation && self.room() == Some(id) => {
                match result {
                    Ok(keys) => self.dialog = Some(Dialog::Keys(keys)),
                    Err(e) => self.status = e,
                }
            }
            Ui::StartCall(id, label, direct) => self.start_call(id, label, direct),
            Ui::Answer(accept) => return self.answer(accept),
            Ui::InviteAnswered(gen, id, result)
                if gen == self.generation && self.call.as_ref().is_some_and(|c| c.room == id) =>
            {
                match result {
                    Ok(()) => {
                        self.join(id);
                        return self.directory();
                    }
                    Err(e) => {
                        self.stop_call();
                        self.status = e;
                    }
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
            Ui::Capture(source) => return self.capture(source),
            Ui::CaptureEnded(sequence, source) => {
                if let Some(call) = &mut self.call {
                    if call
                        .captures
                        .get(&source)
                        .is_some_and(|(current, _)| *current == sequence)
                    {
                        call.captures.remove(&source);
                        self.status = match source {
                            video::Source::Camera => {
                                "Camera capture ended or permission was denied"
                            }
                            video::Source::Screen => {
                                "Screen sharing ended or permission was denied"
                            }
                        }
                        .into();
                    }
                }
            }
            Ui::ExpireVideo => {
                if let Some(call) = &mut self.call {
                    call.video
                        .retain(|_, (time, _)| time.elapsed() < Duration::from_secs(3));
                    if call.zoom.is_some_and(|key| !call.video.contains_key(&key)) {
                        call.zoom = None;
                    }
                }
            }
            Ui::Zoom(key) => {
                if let Some(call) = &mut self.call {
                    call.zoom = (call.zoom != Some(key)).then_some(key);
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
            _ => {}
        }
        Task::none()
    }

    pub fn room(&self) -> Option<i64> {
        self.active.as_ref().map(|a| a.0)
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
        self.dialog = None;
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
            || !matches!(self.dialog, Some(Dialog::Totp { .. }))
        {
            return Task::none();
        }
        let code = if matches!(action, TotpAction::Prepare) {
            None
        } else {
            if self.totp.len() != 6 || !self.totp.bytes().all(|b| b.is_ascii_digit()) {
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
        let password = std::mem::take(&mut self.password);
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

    fn save(&self) {
        if let Some(store) = &self.store {
            store.save(&self.settings);
        }
    }

    fn merge_instances(&mut self, list: &Instances) {
        for (network, entries) in [(Network::Clear, &list.clearnet), (Network::Ygg, &list.ygg)] {
            for entry in entries {
                if !self
                    .instances
                    .iter()
                    .any(|(n, e)| *n == network && e.url == entry.url)
                    && safe_link(&entry.url)
                {
                    self.instances.push((network, entry.clone()));
                }
            }
        }
    }

    fn authenticate(&mut self, register: bool) -> Task<Ui> {
        if self.busy
            || self.online.is_some()
            || self.username.trim().is_empty()
            || self.password.is_empty()
        {
            return Task::none();
        }
        let Some(store) = self.store.clone() else {
            self.status = "Could not open the identity pin database".into();
            return Task::none();
        };
        self.busy = true;
        self.status.clear();
        self.generation = self.generation.wrapping_add(1);
        self.save();
        let generation = self.generation;
        let settings = self.settings.clone();
        let name = self.username.trim().to_owned();
        let password = std::mem::take(&mut self.password);
        let totp = std::mem::take(&mut self.totp);
        Task::perform(
            async move {
                let ca = if settings.ca.as_os_str().is_empty() {
                    Vec::new()
                } else {
                    tokio::fs::read(&settings.ca).await.map_err(|_| {
                        AuthFailure::Other("Could not read the selected certificate".into())
                    })?
                };
                let (api, node) = match settings.network {
                    Network::Clear => (
                        Api::new(&settings.endpoint, Network::Clear, "", &ca)
                            .map_err(|e| AuthFailure::Other(e.to_string()))?,
                        None,
                    ),
                    Network::Ygg => crate::ygg::connect(&settings.endpoint, &settings.proxy, &ca)
                        .await
                        .map_err(AuthFailure::Other)?,
                };
                let pins = Arc::new(InstancePins::new(store, settings.network, api.origin()));
                if settings.remember && !register && totp.is_empty() {
                    if let Some((api, session)) =
                        resume_saved(&api, settings.network, &name, &password).await
                    {
                        return Ok(Arc::new(Online {
                            api,
                            session,
                            pins,
                            _node: node,
                            saved: true,
                        }));
                    }
                }
                let (api, session, record) = api
                    .authenticate(name, password.clone(), register, totp)
                    .await
                    .map_err(|e| {
                        if matches!(e, belka_api::Error::Totp) {
                            AuthFailure::Totp(password)
                        } else {
                            AuthFailure::Other(e.to_string())
                        }
                    })?;
                let saved = if settings.remember {
                    let (origin, user) = (api.origin().to_owned(), session.username.clone());
                    tokio::task::spawn_blocking(move || {
                        store::store_session(settings.network, &origin, &user, &record).is_some()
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
                    _node: node,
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
                return Task::none();
            }
            Err(AuthFailure::Other(message)) => {
                self.status = message;
                return Task::none();
            }
        };
        self.needs_totp = false;
        self.settings.endpoint = online.api.origin().to_owned();
        self.save();
        self.panel = Panel::Chat;
        if self.settings.remember && !online.saved {
            self.status = self
                .language
                .get("Could not save your session in the system keychain")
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
        self.socket_generation = self.socket_generation.wrapping_add(1);
        let socket = self.socket_generation;
        let (commands, rx) = mpsc::channel(32);
        let (updates, events) = mpsc::channel(64);
        self.ctl = Some(commands);
        tokio::spawn(belka_api::control(api, rx, updates));
        Task::run(receiver_stream(events), move |event| {
            Ui::Ws(gen, socket, Arc::new(event))
        })
    }

    fn reset(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.ctl = None;
        self.alternate_pending = false;
        self.last_alternate = None;
        self.online = None;
        self.connected = false;
        self.busy = false;
        self.totp_busy = false;
        self.needs_totp = false;
        self.password = Zeroizing::default();
        self.totp = Zeroizing::default();
        self.stop_call();
        self.clear_chat();
        self.panel = Panel::Chat;
        self.conversations.clear();
        self.server = None;
        self.channels.clear();
        self.lists = Arc::default();
        self.presence.clear();
        self.found.clear();
        self.search.clear();
        self.nickname.clear();
        self.name.clear();
        self.invite.clear();
        self.group_user.clear();
        self.show_profile = None;
        self.profile_requested = None;
        self.dialog = None;
        self.message_limit = 5000;
        self.rtc_config = RtcConfig::default();
        self.status.clear();
        self.check = None;
        self.mute_until = None;
        self.sending = false;
        self.last_send = None;
        self.last_notice = None;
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
                let (profile, friends, requests, rooms, servers, calls) = tokio::join!(
                    api.get("/me"),
                    api.get("/friends"),
                    api.get("/friends/requests"),
                    api.get("/room-invites"),
                    api.get("/servers"),
                    api.get("/call-invites"),
                );
                Arc::new(Lists {
                    profile: profile.ok(),
                    friends: friends.unwrap_or_default(),
                    requests: requests.unwrap_or_default(),
                    rooms: rooms.unwrap_or_default(),
                    servers: servers.unwrap_or_default(),
                    calls: calls.unwrap_or_default(),
                })
            },
            move |lists| Ui::Lists(gen, lists),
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
        self.active = None;
        self.messages.clear();
        self.members.clear();
        self.draft.clear();
        self.reply = None;
        self.highlight = None;
        self.stop_sound = None;
        self.stop_recording = None;
        self.recording_since = None;
        self.playing = None;
        self.loading = false;
    }

    fn select(&mut self, id: i64, label: String) -> Task<Ui> {
        if self.room() != Some(id) {
            self.clear_chat();
        }
        self.panel = Panel::Chat;
        self.active = Some((id, label));
        self.status.clear();
        Task::batch([self.load_chat(id, false), self.mark_read()])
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
                let (messages, members) =
                    tokio::join!(online.api.get::<Vec<Message>>(&path), async {
                        if older {
                            Ok(Vec::new())
                        } else {
                            online
                                .api
                                .get(&format!("/conversations/{id}/members"))
                                .await
                        }
                    });
                let messages = messages
                    .map_err(error)?
                    .into_iter()
                    .map(|m| ChatMessage::new(m, &online))
                    .collect();
                Ok((messages, members.unwrap_or_default()))
            },
            move |result| Ui::Loaded(gen, rev, id, older, result),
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

    fn mark_read(&self) -> Task<Ui> {
        let (Some(id), Some(online)) = (self.room(), &self.online) else {
            return Task::none();
        };
        if !self.window_focused || self.panel != Panel::Chat {
            return Task::none();
        }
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
            || self.draft.trim().is_empty()
            || self.draft.chars().count() > self.message_limit
        {
            return Task::none();
        }
        let plain = self.draft.trim().to_owned();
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
            self.status = "Message is too long".into();
            return Task::none();
        }
        self.last_send = Some(Instant::now());
        self.sending = true;
        self.status.clear();
        let draft = self.draft.clone();
        let reply_id = self.reply.as_ref().map(|r| r.id);
        let gen = self.generation;
        Task::perform(
            async move {
                (
                    draft,
                    reply_id,
                    online
                        .api
                        .send_encrypted(&online.session, online.pins.as_ref(), id, &text)
                        .await
                        .map_err(error),
                )
            },
            move |(draft, reply_id, result)| Ui::SentDraft(gen, id, draft, reply_id, result),
        )
    }

    fn search(&self) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        let query = self.search.trim().to_owned();
        if query.is_empty() {
            return Task::none();
        }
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
        let Some(online) = &self.online else {
            return Task::none();
        };
        self.dialog = None;
        let api = online.api.clone();
        let gen = self.generation;
        let room = self.room();
        let voice = self.call.as_ref().map(|c| c.room);
        let name = self.name.trim().to_owned();
        let invite = self.invite.trim().to_owned();
        let nickname = self.nickname.trim().to_owned();
        let group_user = self.group_user.trim().to_owned();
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
                            &json!({ "name": name, "kind": kind }),
                        )
                        .await
                        .map(|_| None),
                    Action::DeleteChannel(server, channel) => api
                        .delete(&format!("/servers/{server}/channels/{channel}"))
                        .await
                        .map(|_| None),
                    Action::JoinServer => {
                        let code = invite.rsplit('/').find(|s| !s.is_empty()).unwrap_or("");
                        if code.is_empty()
                            || !code
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                        {
                            return Err(belka_api::Error::Endpoint);
                        }
                        post_empty(&api, &format!("/invites/{code}/join"))
                            .await
                            .map(|_| None)
                    }
                    Action::SetPresence(status) => api
                        .post("/me/presence", &json!({ "status": status }))
                        .await
                        .map(|_| None),
                    Action::Nickname => api
                        .post("/me/nickname", &json!({ "nickname": nickname }))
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
                    Action::InstallUpdate => post_empty(&api, "/admin/install-update")
                        .await
                        .map(|_| None),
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
                };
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
                let members: Vec<belka_protocol::Peer> = api
                    .get(&format!("/conversations/{id}/keys"))
                    .await
                    .map_err(error)?;
                members
                    .into_iter()
                    .map(|m| {
                        Ok((
                            m.username,
                            belka_crypto::fingerprint(&m.crypto_public_key).map_err(error)?,
                        ))
                    })
                    .collect()
            },
            move |result| Ui::GetKeys(gen, id, result),
        )
    }

    fn upload(&mut self) -> Task<Ui> {
        self.dialog = None;
        let Some(id) = self.room() else {
            return Task::none();
        };
        let gen = self.generation;
        Task::perform(
            async move {
                let Some(file) = rfd::AsyncFileDialog::new().pick_file().await else {
                    return Ok(None);
                };
                belka_api::upload_file(file.path().to_owned())
                    .await
                    .map(Some)
            },
            move |result| Ui::Uploaded(gen, id, result),
        )
    }

    fn voice_clip(&mut self, id: i64) -> Task<Ui> {
        self.stop_sound = None;
        self.playback_sequence = self.playback_sequence.wrapping_add(1);
        if self.playing.take() == Some(id) {
            return Task::none();
        }
        let Some(online) = &self.online else {
            return Task::none();
        };
        let api = online.api.clone();
        let (gen, sequence) = (self.generation, self.playback_sequence);
        self.playing = Some(id);
        Task::perform(
            async move {
                api.get_bytes(&format!("/voice-messages/{id}"))
                    .await
                    .map_err(error)
            },
            move |bytes| Ui::VoiceClip(gen, sequence, id, bytes),
        )
    }

    fn server_event(&mut self, update: &Update) -> Task<Ui> {
        match update {
            Update::Link(Link::Connected) => {
                self.connected = true;
                if let Some(call) = &self.call {
                    if call.phase == CallPhase::Active {
                        self.join(call.room);
                    }
                }
                if let Some(room) = self.room() {
                    return Task::batch([
                        self.refresh(),
                        self.directory(),
                        self.load_chat(room, false),
                    ]);
                }
                return Task::batch([self.refresh(), self.directory()]);
            }
            Update::Link(Link::Disconnected) => {
                self.connected = false;
                self.stop_media = None;
                self.stop_rtc();
                if let Some(call) = &mut self.call {
                    call.ready = false;
                    call.captures.clear();
                    call.video_tx = None;
                }
                return self.alternate_route();
            }
            Update::Link(Link::Expired)
            | Update::Event(Event::SessionsChanged(_) | Event::SessionRevoked(_)) => {
                let previous = self.online.clone();
                let network = self.settings.network;
                self.reset();
                self.status = "Session expired. Log in again.".into();
                if let Some(online) = previous {
                    return Task::perform(forget_saved(network, online), |_| Ui::Noop);
                }
            }
            Update::Event(Event::Message(message)) => {
                let other = self.mine() != Some(message.sender.user_id);
                let open = self.room() == Some(message.conversation_id);
                let mut tasks = vec![];
                if open {
                    if let Some(online) = &self.online {
                        let item = ChatMessage::new(message.clone(), online);
                        if other && self.settings.autoplay && self.window_focused {
                            if let Some(voice) = &item.voice {
                                tasks.push(self.voice_clip(voice.id));
                            }
                        }
                        self.insert_message(item);
                        tasks.push(scrollable::snap_to(
                            message_scroll(),
                            scrollable::RelativeOffset::END,
                        ));
                    }
                }
                if other {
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
            }
            Update::Event(Event::MessageMuted(_)) => return self.mute_time(),
            Update::Event(Event::AccountDeleted(event)) if self.mine() == Some(event.user_id) => {
                self.reset()
            }
            Update::Event(Event::MessageDeleted(event))
                if self.room() == Some(event.conversation_id) =>
            {
                self.messages.clear();
                return self.load_chat(event.conversation_id, false);
            }
            Update::Event(Event::MessageReactions(event))
                if self.room() == Some(event.conversation_id) =>
            {
                return self.load_chat(event.conversation_id, false)
            }
            Update::Event(Event::HistoryReset(_) | Event::VoiceDeleted(_)) => {
                if let Some(id) = self.room() {
                    self.messages.clear();
                    return self.load_chat(id, false);
                }
            }
            Update::Event(
                Event::NicknameChanged(_)
                | Event::AccountDeleted(_)
                | Event::ConversationDeleted(_),
            ) => {
                let task = self
                    .room()
                    .map_or_else(Task::none, |id| self.load_chat(id, false));
                return Task::batch([self.refresh(), self.directory(), task]);
            }
            Update::Event(
                Event::FriendRequest(_)
                | Event::FriendAccepted(_)
                | Event::FriendDeclined(_)
                | Event::FriendRemoved(_)
                | Event::RoomInvite(_)
                | Event::ConversationCreated(_),
            ) => return Task::batch([self.refresh(), self.directory()]),
            Update::Event(
                Event::ServerRosterChanged(_)
                | Event::MemberRoleChanged(_)
                | Event::ServerMembershipChanged(_)
                | Event::ChannelCreated(_),
            ) => {
                return Task::batch([
                    self.directory(),
                    self.server
                        .map_or_else(Task::none, |id| self.load_channels(id)),
                ]);
            }
            Update::Event(Event::ChannelDeleted(data)) => {
                if let Some(id) = data["id"].as_i64() {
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
            Update::Event(Event::CallIncoming(call)) => self.incoming(call, true),
            Update::Event(Event::CallInvite(call)) => self.incoming(call, false),
            Update::Event(Event::CallAccepted(event) | Event::CallMoved(event)) => {
                if let Some(call) = &mut self.call {
                    if call.phase != CallPhase::Incoming {
                        call.phase = CallPhase::Active;
                        call.room = event.conversation_id;
                        let room = call.room;
                        self.join(room);
                    }
                }
            }
            Update::Event(
                Event::CallAcceptedElsewhere(event)
                | Event::CallDeclined(event)
                | Event::CallCancelled(event)
                | Event::CallEnded(event)
                | Event::CallLeft(event)
                | Event::CallBusy(event)
                | Event::CallError(event),
            ) => {
                if self.call.as_ref().is_some_and(|call| {
                    call.room == event.conversation_id
                        || event.invite_id.is_some()
                            && call.invite.as_ref().and_then(|c| c.invite_id) == event.invite_id
                }) {
                    self.stop_call();
                    if let Some(message) = &event.message {
                        self.status = message.clone();
                    }
                }
            }
            Update::Event(Event::VoiceRoster(roster)) => return self.relay(roster),
            Update::Event(Event::VoicePresence(value)) => {
                if let Some(call) = &mut self.call {
                    if value["conversation_id"].as_i64() == Some(call.room) {
                        if let Ok(users) = serde_json::from_value(value["members"].clone()) {
                            call.roster = users;
                            call.rtc_users = call.roster.iter().map(|user| user.user_id).collect();
                            if let Some(tx) = &call.recipients {
                                tx.send_replace(call.rtc_users.clone());
                            }
                            if let Some(rtc) = &self.rtc {
                                let _ = rtc
                                    .try_send(belka_webrtc::Input::Roster(call.rtc_users.clone()));
                            }
                        }
                    }
                }
            }
            Update::Event(Event::VoiceSignal(signal)) => {
                if let Some(rtc) = &self.rtc {
                    let _ = rtc.try_send(belka_webrtc::Input::Signal(signal.clone()));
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
                    }
                }
            }
            Update::Event(Event::VoiceReplaced(event)) => {
                if self
                    .call
                    .as_ref()
                    .is_some_and(|call| call.room == event.conversation_id)
                {
                    self.stop_call();
                }
            }
            Update::Event(Event::VoiceError(value)) => {
                if let Some(message) = value["message"].as_str() {
                    self.status = message.to_owned();
                }
            }
            _ => {}
        }
        Task::none()
    }

    fn alternate_route(&mut self) -> Task<Ui> {
        let Some(online) = &self.online else {
            return Task::none();
        };
        if self.settings.network != Network::Ygg
            || !self.settings.proxy.contains(',')
            || self.alternate_pending
            || self
                .last_alternate
                .is_some_and(|last| last.elapsed() < Duration::from_secs(8))
        {
            return Task::none();
        }
        self.alternate_pending = true;
        self.last_alternate = Some(Instant::now());
        let (gen, socket) = (self.generation, self.socket_generation);
        let settings = self.settings.clone();
        let online = online.clone();
        Task::perform(
            async move {
                let ca = if settings.ca.as_os_str().is_empty() {
                    Vec::new()
                } else {
                    tokio::fs::read(&settings.ca).await.ok()?
                };
                let transport = crate::ygg::alternate(
                    online.api.origin(),
                    &settings.proxy,
                    &ca,
                    Some(&online.api),
                )
                .await?;
                let api = online.api.move_session_to(transport).ok()?;
                Some(Arc::new(Online {
                    api,
                    session: online.session.clone(),
                    pins: online.pins.clone(),
                    _node: None,
                    saved: online.saved,
                }))
            },
            move |candidate| Ui::Alternate(gen, socket, candidate),
        )
    }

    fn notify(&mut self, message: &Message, open: bool) {
        let now = Instant::now();
        if !self.settings.mute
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
        if !self.settings.mute && (!self.window_focused || !open) {
            let who = message.display_name.clone();
            let body = self.language.get("New message");
            let _ = std::thread::Builder::new()
                .name("belka-notification".into())
                .spawn(move || {
                    let _ = notify_rust::Notification::new()
                        .appname("Belka")
                        .summary(&who)
                        .body(body)
                        .show();
                });
        }
    }

    fn command(&self, command: Command) -> bool {
        self.connected
            && self
                .ctl
                .as_ref()
                .is_some_and(|tx| tx.try_send(command).is_ok())
    }

    fn start_call(&mut self, id: i64, label: String, direct: bool) {
        if self.call.is_some() || !self.connected {
            return;
        }
        self.stop_recording = None;
        self.recording_since = None;
        let phase = if direct {
            CallPhase::Outgoing
        } else {
            CallPhase::Active
        };
        self.call = Some(Call::new(id, label, phase, None, direct));
        if direct {
            self.command(Command::CallInvite {
                conversation_id: id,
            });
        } else {
            self.join(id);
        }
    }

    fn incoming(&mut self, event: &CallEvent, direct: bool) {
        if self.call.is_some() {
            return;
        }
        let room = event.voice_conversation_id.unwrap_or(event.conversation_id);
        if room == 0 {
            return;
        }
        self.stop_recording = None;
        self.recording_since = None;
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
        self.call = Some(Call::new(
            room,
            label,
            CallPhase::Incoming,
            (!direct).then(|| event.clone()),
            direct,
        ));
        let (stop, rx) = oneshot::channel();
        self.stop_ring = Some(stop);
        belka_media::play(RING.to_vec(), true, Some(rx));
    }

    fn answer(&mut self, accept: bool) -> Task<Ui> {
        let Some(call) = &mut self.call else {
            return Task::none();
        };
        if call.phase != CallPhase::Incoming {
            return Task::none();
        }
        let (id, invite) = (call.room, call.invite.clone());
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
                        Ui::InviteAnswered(gen, id, result)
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
    }

    fn stop_call(&mut self) {
        self.stop_rtc();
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
        if let Some(call) = &self.call {
            call.playback.clear_rtc();
        }
    }

    fn sync_rtc(&mut self) {
        if self.rtc_config.media_transport.as_deref() != Some("webrtc") {
            self.stop_rtc();
            return;
        }
        if self.rtc.as_ref().is_some_and(|rtc| !rtc.is_closed()) {
            return;
        }
        let (Some(call), Some(control), Some(id)) = (&self.call, &self.ctl, self.mine()) else {
            return;
        };
        if call.phase != CallPhase::Active || self.stop_media.is_none() {
            return;
        }
        let (tx, rx) = mpsc::channel(64);
        let (samples, mut audio) = mpsc::channel::<belka_webrtc::Frame>(32);
        let playback = call.playback.clone();
        let servers = self.rtc_config.ice_servers.clone();
        let room = call.room;
        let control = control.clone();
        let _ = tx.try_send(belka_webrtc::Input::Roster(call.rtc_users.clone()));
        self.rtc = Some(tx);
        self.rtc_audio = Some(tokio::spawn(async move {
            while let Some(frame) = audio.recv().await {
                playback.rtc(frame.peer, frame.received, frame.samples);
            }
        }));
        tokio::spawn(async move {
            let _ = belka_webrtc::receive(room, id, servers, rx, control, samples).await;
        });
    }

    fn relay(&mut self, roster: &VoiceRoster) -> Task<Ui> {
        let (Some(call), Some(online), Some(control)) = (&mut self.call, &self.online, &self.ctl)
        else {
            return Task::none();
        };
        if call.room != roster.conversation_id || call.phase != CallPhase::Active {
            return Task::none();
        }
        call.roster
            .retain(|user| roster.users.contains(&user.user_id));
        call.rtc_users = roster.users.clone();
        call.captures.clear();
        let (video_tx, video_rx) = mpsc::channel(4);
        call.video_tx = Some(video_tx);
        let (recipients, peers) = watch::channel(roster.users.clone());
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
        };
        tokio::spawn(relay.run(tx, ended));
        self.sync_rtc();
        Task::run(receiver_stream(rx), move |notice| {
            Ui::Relay(gen, media, notice)
        })
    }

    fn capture(&mut self, source: video::Source) -> Task<Ui> {
        let own = self.mine();
        let Some(call) = &mut self.call else {
            return Task::none();
        };
        if call.captures.remove(&source).is_some() {
            if let Some(user) = own {
                call.video.remove(&(user, source.wire_kind()));
            }
            return Task::none();
        }
        let Some(tx) = call.video_tx.clone().filter(|_| call.ready) else {
            return Task::none();
        };
        self.capture_generation = self.capture_generation.wrapping_add(1);
        let sequence = self.capture_generation;
        let (end, rx) = oneshot::channel();
        match video::start(source, tx, move |source| {
            let _ = end.send(source);
        }) {
            Ok(handle) => {
                call.captures.insert(source, (sequence, handle));
                Task::perform(rx, move |value| {
                    value.map_or(Ui::Noop, |source| Ui::CaptureEnded(sequence, source))
                })
            }
            Err(_) => {
                self.status = "Could not start video capture".into();
                Task::none()
            }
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
                if !output {
                    self.status = "No audio output is available".into();
                } else if !microphone {
                    self.status = "Microphone unavailable. Listening only.".into();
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
                            iced::widget::image::Handle::from_rgba(width, height, rgba.to_vec()),
                        ),
                    );
                }
            }
            Notice::Stopped | Notice::Failed(_) => {
                call.ready = false;
                call.captures.clear();
                call.video_tx = None;
                call.attempts += 1;
                if let Notice::Failed(message) = notice {
                    self.status = message;
                }
                if call.attempts > 10 {
                    return Task::none();
                }
                let delay = Duration::from_millis((1200 * u64::from(call.attempts)).min(8000));
                let (gen, media) = (self.generation, self.media_generation);
                return Task::perform(tokio::time::sleep(delay), move |_| Ui::Rejoin(gen, media));
            }
        }
        Task::none()
    }
}

impl Call {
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
            speaking: HashSet::new(),
            video: BTreeMap::new(),
            zoom: None,
            playback: belka_media::Playback::default(),
            rtc_users: Vec::new(),
            captures: HashMap::new(),
            video_tx: None,
            recipients: None,
            attempts: 0,
        }
    }
}
