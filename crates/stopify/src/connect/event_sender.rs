//! Playback reporting so Spotify sees listening history, stats and presence.
use super::*;
use ring::digest::{digest, SHA1_FOR_LEGACY_USE_ONLY};
use stopify_core::user_data::data_dir;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

const URL: &str = "https://spclient.wg.spotify.com/gabo-receiver-service/v3/events/";
const PRESENCE: &str = "https://spclient.wg.spotify.com/presence2/publish/user/";
const RESUME: &str =
    "https://spclient.wg.spotify.com/herodotus/spotify.resumption.v1.ResumePointRevisionService/CreateResumePointRevision";
const CLIENT_ID: [u8; 16] = [
    0x65, 0xb7, 0x08, 0x07, 0x3f, 0xc0, 0x48, 0x0e, 0xa9, 0x2a, 0x07, 0x72, 0x33, 0xca, 0x87, 0xbd,
];
const APP_ID: [u8; 16] = [
    0x4c, 0x26, 0x9c, 0xe7, 0xad, 0xd4, 0x77, 0x76, 0xa4, 0x1a, 0xf1, 0x4c, 0xf6, 0x8d, 0x9c, 0xac,
];

#[derive(Serialize, Deserialize, Default)]
struct Saved {
    installation_id: String,
    sequence: u64,
    #[serde(default)]
    clock_id: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayReport {
    pub track_uri: String,
    pub context_uri: String,
    pub context_index: u32,
    pub shuffle: bool,
    pub start_ms: u64,
    pub end_ms: u64,
    pub duration_ms: u64,
    #[serde(default)]
    pub track_duration_ms: u64,
    #[serde(default)]
    pub start_pos_ms: u64,
    #[serde(default)]
    pub end_pos_ms: u64,
    #[serde(default)]
    pub mono_start_ms: u64,
    #[serde(default)]
    pub mono_end_ms: u64,
    #[serde(default = "default_reason_start")]
    pub reason_start: String,
    #[serde(default = "default_reason_end")]
    pub reason_end: String,
    #[serde(default = "default_bitrate")]
    pub bitrate: String,
}

fn default_reason_start() -> String {
    "playbtn".into()
}

fn default_reason_end() -> String {
    "trackdone".into()
}

fn default_bitrate() -> String {
    "Vorbis 160 kbps".into()
}

fn bitrate_for(stream_format: Option<u32>, format_label: &str) -> String {
    match stream_format {
        Some(22) => "FLAC 24-bit".into(),
        Some(16) => "FLAC 16-bit".into(),
        Some(2) => "Vorbis 320 kbps".into(),
        Some(1) => "Vorbis 160 kbps".into(),
        Some(0) => "Vorbis 96 kbps".into(),
        _ if format_label.starts_with("FLAC 24-bit") => "FLAC 24-bit".into(),
        _ if format_label.starts_with("FLAC ") => "FLAC 16-bit".into(),
        _ if format_label.starts_with("Ogg Vorbis 320") => "Vorbis 320 kbps".into(),
        _ if format_label.starts_with("Ogg Vorbis 96") => "Vorbis 96 kbps".into(),
        _ => "Vorbis 160 kbps".into(),
    }
}

struct Playing {
    track_uri: String,
    context_uri: String,
    finished_serial: u64,
    skip_serial: u64,
    playback_generation: u64,
    context_index: u32,
    shuffle: bool,
    listened_ms: u64,
    duration_ms: u64,
    start_pos_ms: u64,
    end_pos_ms: u64,
    mono_start_ms: u64,
    reason_start: &'static str,
    bitrate: String,
    last_tick: Instant,
    was_playing: bool,
}

pub struct PlayTracker {
    current: Option<Playing>,
    epoch: Instant,
    /// Keeps monotonic values strictly positive and advancing even in tests where `epoch == now`.
    mono_base_ms: u64,
}

impl PlayTracker {
    pub fn new() -> Self {
        Self {
            current: None,
            epoch: Instant::now(),
            mono_base_ms: 1_000,
        }
    }

    fn mono_at(&self, now: Instant) -> u64 {
        self.mono_base_ms
            .saturating_add(now.saturating_duration_since(self.epoch).as_millis() as u64)
    }

    pub fn observe(&mut self, s: &PlayerState, now: Instant, wall_ms: u64) -> Option<PlayReport> {
        let uri = s.now_playing.as_ref().map(|t| t.uri.clone());
        let valid = uri.as_deref().is_some_and(reportable);
        let context = if s.context_uri.starts_with("spotify:")
            && !s.context_uri.starts_with("spotify:local")
        {
            s.context_uri.clone()
        } else {
            uri.clone().unwrap_or_default()
        };
        let same = valid
            && self.current.as_ref().is_some_and(|c| {
                Some(c.track_uri.as_str()) == uri.as_deref()
                    && c.finished_serial == s.finished_serial
                    && c.playback_generation == s.playback_generation
                    && c.context_index as usize == s.context_index
                    && c.context_uri == context
            });
        let playing = s.is_playing() && !s.audio_loading;
        let mono_now = self.mono_at(now);
        let mut report = None;
        let mut next_reason_start = "playbtn";
        if let Some(mut cur) = self.current.take() {
            let elapsed = now.saturating_duration_since(cur.last_tick).as_millis() as u64;
            if cur.was_playing {
                cur.listened_ms = cur.listened_ms.saturating_add(elapsed);
            }
            if same {
                cur.duration_ms = s.duration_ms;
                cur.shuffle = s.shuffle;
                cur.skip_serial = s.skip_serial;
                if playing {
                    cur.end_pos_ms = s.position_ms;
                }
                if s.stream_format.is_some() || !s.format_label.is_empty() {
                    cur.bitrate = bitrate_for(s.stream_format, &s.format_label);
                }
                cur.last_tick = now;
                cur.was_playing = playing;
                self.current = Some(cur);
                return None;
            }
            let finished_naturally = s.finished_serial != cur.finished_serial;
            let skipped = s.skip_serial != cur.skip_serial;
            let reason_end = if finished_naturally {
                next_reason_start = "trackdone";
                "trackdone"
            } else if skipped {
                next_reason_start = "fwdbtn";
                "fwdbtn"
            } else if valid {
                next_reason_start = "clickrow";
                "endplay"
            } else {
                "endplay"
            };
            if should_report(cur.listened_ms, cur.duration_ms) {
                let listened = cur.listened_ms.max(1);
                let track_dur = cur.duration_ms.max(listened);
                let end_pos = if finished_naturally {
                    track_dur
                } else {
                    cur.end_pos_ms.max(cur.start_pos_ms.saturating_add(listened)).min(track_dur)
                };
                let mono_end = mono_now.max(cur.mono_start_ms.saturating_add(listened));
                let mono_start = mono_end.saturating_sub(listened);
                report = Some(PlayReport {
                    track_uri: cur.track_uri,
                    context_uri: cur.context_uri,
                    context_index: cur.context_index,
                    shuffle: cur.shuffle,
                    start_ms: wall_ms.saturating_sub(listened),
                    end_ms: wall_ms,
                    duration_ms: listened,
                    track_duration_ms: track_dur,
                    start_pos_ms: cur.start_pos_ms.min(end_pos),
                    end_pos_ms: end_pos,
                    mono_start_ms: mono_start,
                    mono_end_ms: mono_end,
                    reason_start: cur.reason_start.into(),
                    reason_end: reason_end.into(),
                    bitrate: cur.bitrate,
                });
            }
        }
        if valid {
            let track_uri = uri.unwrap();
            let context_uri = if context.is_empty() {
                track_uri.clone()
            } else {
                context
            };
            self.current = Some(Playing {
                track_uri,
                context_uri,
                finished_serial: s.finished_serial,
                skip_serial: s.skip_serial,
                playback_generation: s.playback_generation,
                context_index: s.context_index as u32,
                shuffle: s.shuffle,
                listened_ms: 0,
                duration_ms: s.duration_ms,
                start_pos_ms: s.position_ms,
                end_pos_ms: s.position_ms,
                mono_start_ms: mono_now,
                reason_start: next_reason_start,
                bitrate: bitrate_for(s.stream_format, &s.format_label),
                last_tick: now,
                was_playing: playing,
            });
        }
        report
    }

    pub fn finish(&mut self, now: Instant, wall_ms: u64) -> Option<PlayReport> {
        let mut cur = self.current.take()?;
        if cur.was_playing {
            let elapsed = now.saturating_duration_since(cur.last_tick).as_millis() as u64;
            cur.listened_ms = cur.listened_ms.saturating_add(elapsed);
        }
        let mono_now = self.mono_at(now);
        should_report(cur.listened_ms, cur.duration_ms).then(|| {
            let listened = cur.listened_ms.max(1);
            let track_dur = cur.duration_ms.max(listened);
            let end_pos = cur
                .end_pos_ms
                .max(cur.start_pos_ms.saturating_add(listened))
                .min(track_dur);
            let mono_end = mono_now.max(cur.mono_start_ms.saturating_add(listened));
            let mono_start = mono_end.saturating_sub(listened);
            PlayReport {
                track_uri: cur.track_uri,
                context_uri: cur.context_uri,
                context_index: cur.context_index,
                shuffle: cur.shuffle,
                start_ms: wall_ms.saturating_sub(listened),
                end_ms: wall_ms,
                duration_ms: listened,
                track_duration_ms: track_dur,
                start_pos_ms: cur.start_pos_ms.min(end_pos),
                end_pos_ms: end_pos,
                mono_start_ms: mono_start,
                mono_end_ms: mono_end,
                reason_start: cur.reason_start.into(),
                reason_end: "endplay".into(),
                bitrate: cur.bitrate,
            }
        })
    }
}

fn reportable(uri: &str) -> bool {
    uri.starts_with("spotify:track:") || uri.starts_with("spotify:episode:")
}

fn should_report(listened_ms: u64, duration_ms: u64) -> bool {
    listened_ms >= 30_000 || (duration_ms > 0 && listened_ms.saturating_mul(2) >= duration_ms)
}

/// A play on its way to Spotify. Its numbers are given once, so sending it again after a lost
/// answer does not count it twice.
#[derive(Clone, Serialize, Deserialize)]
struct Outgoing {
    report: PlayReport,
    user: String,
    sequence: u64,
    ids: [[u8; 16]; 3],
}

/// Plays that were not sent yet. They outlive the app and a lost connection.
struct Outbox {
    dir: PathBuf,
    saved: Saved,
    install: [u8; 16],
    waiting: Vec<Outgoing>,
}

/// After this long Spotify has closed the day, and more than this many is no listener.
const KEEP_MS: u64 = 14 * 24 * 3600 * 1000;
const KEEP: usize = 2000;

impl Outbox {
    fn open(dir: PathBuf) -> Self {
        let read = |name: &str| fs::read(dir.join(name)).ok();
        let mut saved = read("event_sender.json").and_then(|b| serde_json::from_slice::<Saved>(&b).ok()).unwrap_or_default();
        let install = decode_hex16(&saved.installation_id).unwrap_or_else(|| Uuid::new_v4().into_bytes());
        saved.installation_id = hex(&install);
        saved.sequence = saved.sequence.max(1);
        saved.clock_id = saved.clock_id.saturating_add(1).max(1);
        let waiting = read("unsent_plays.json").and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let outbox = Self { dir, saved, install, waiting };
        outbox.write("event_sender.json", &outbox.saved);
        outbox
    }
    fn write(&self, name: &str, value: &impl Serialize) {
        stopify_core::util::replace_file(&self.dir.join(name), serde_json::to_vec(value).unwrap_or_default());
    }
    fn add(&mut self, report: PlayReport, user: String) {
        let sequence = self.saved.sequence;
        // The play and its segment are two events.
        self.saved.sequence = sequence.wrapping_add(2).max(1);
        self.write("event_sender.json", &self.saved);
        let ids = [0; 3].map(|_| Uuid::new_v4().into_bytes());
        self.waiting.push(Outgoing { report, user, sequence, ids });
        let extra = self.waiting.len().saturating_sub(KEEP);
        self.waiting.drain(..extra);
        self.write("unsent_plays.json", &self.waiting);
    }
    fn next(&mut self, user: &str, now_ms: u64) -> Option<Outgoing> {
        self.waiting.retain(|o| o.report.end_ms.saturating_add(KEEP_MS) > now_ms);
        self.waiting.iter().find(|o| o.user == user).cloned()
    }
    fn done(&mut self, sequence: u64) {
        self.waiting.retain(|o| o.sequence != sequence);
        self.write("unsent_plays.json", &self.waiting);
    }
}

impl Outgoing {
    fn body(&self, install: &[u8; 16], clock_id: u64, device_id: &str) -> Vec<u8> {
        let mut seq_input = install.to_vec();
        seq_input.push(b'_');
        seq_input.extend_from_slice(self.user.as_bytes());
        let sequence_id = digest(&SHA1_FOR_LEGACY_USE_ONLY, &seq_input);
        let [playback, stream, trace] = &self.ids;
        let r = &self.report;
        let mut body = Vec::new();
        for (n, name, data) in [
            (0, "RawCoreStreamSegment", core_data(r, device_id, playback, stream, trace)),
            (1, "RawCoreStream", stream_data(r, device_id, playback, stream, trace)),
        ] {
            put_bytes(
                &mut body,
                1,
                &event_body(name, &data, r, install, clock_id, sequence_id.as_ref(), self.sequence + n),
            );
        }
        body
    }
}

/// What became of an attempt to send a play.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sent {
    Done,
    /// Spotify does not want this one. Sending it again changes nothing.
    Refused,
    Later,
}
fn outcome(status: Option<u16>) -> Sent {
    match status {
        Some(200..=299) => Sent::Done,
        Some(400 | 404 | 410 | 413 | 415 | 422) => Sent::Refused,
        _ => Sent::Later,
    }
}
fn wait_after(failures: u32) -> Duration {
    Duration::from_secs((15u64 << failures.saturating_sub(1).min(6)).min(600))
}

/// Tells Spotify what was really listened to, so it shows up in the history, the recommendations
/// and Wrapped. Works on its own: Connect may be off or offline.
pub struct History {
    on: watch::Sender<bool>,
    end: watch::Sender<bool>,
    ended: std::sync::mpsc::Receiver<()>,
}

impl History {
    pub fn spawn(session: AuthSession, player: Player, device_id: String, on: bool) -> Self {
        let (on, flag) = watch::channel(on);
        let (end, mut ending) = watch::channel(false);
        let (closed, ended) = std::sync::mpsc::channel();
        // Tests have no listener.
        let run = async move {
            let mut outbox = Outbox::open(data_dir());
            let mut tracker = PlayTracker::new();
            let mut tick = tokio::time::interval(Duration::from_millis(250));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let (results, mut answers) = tokio::sync::mpsc::unbounded_channel::<(u64, Sent)>();
            let (mut busy, mut failures, mut again) = (false, 0, Instant::now());
            let mut pending_no_user: Vec<PlayReport> = Vec::new();
            loop {
                tokio::select! {
                    biased;
                    _ = ending.changed() => break,
                    Some((sequence, sent)) = answers.recv() => {
                        busy = false;
                        if sent == Sent::Later {
                            failures += 1;
                            again = Instant::now() + wait_after(failures);
                        } else {
                            failures = 0;
                            outbox.done(sequence);
                        }
                        continue;
                    }
                    _ = tick.tick() => {}
                }
                let user = session.username().filter(|u| !u.is_empty());
                if let Some(u) = &user {
                    for buffered in pending_no_user.drain(..) {
                        outbox.add(buffered, u.clone());
                    }
                }
                let report = tracker.observe(&player.snapshot(), Instant::now(), now_ms());
                if let Some(report) = report.filter(|_| *flag.borrow()) {
                    if let Some(u) = user.clone() {
                        outbox.add(report, u);
                    } else if pending_no_user.len() < 32 {
                        pending_no_user.push(report);
                    }
                }
                if busy || Instant::now() < again {
                    continue;
                }
                let Some(next) = user.and_then(|user| outbox.next(&user, now_ms())) else { continue };
                busy = true;
                let (session, results) = (session.clone(), results.clone());
                let (install, clock_id, device_id) = (outbox.install, outbox.saved.clock_id, device_id.clone());
                tokio::spawn(async move {
                    let sent = send(&session, &next, &install, clock_id, &device_id).await;
                    let _ = results.send((next.sequence, sent));
                });
            }
            // What plays now is sent with the next start.
            let report = tracker.finish(Instant::now(), now_ms()).filter(|_| *flag.borrow());
            if let Some(u) = session.username().filter(|u| !u.is_empty()) {
                for buffered in pending_no_user.drain(..) {
                    outbox.add(buffered, u.clone());
                }
                if let Some(report) = report {
                    outbox.add(report, u);
                }
            }
            let _ = closed.send(());
        };
        if !cfg!(test) {
            tokio::spawn(run);
        }
        Self { on, end, ended }
    }
    pub fn enable(&self, on: bool) {
        self.on.send_replace(on);
    }
    /// Waits until the last play is written down.
    pub fn close(&self) {
        if self.end.send(true).is_ok() {
            let _ = self.ended.recv_timeout(Duration::from_millis(500));
        }
    }
}

async fn send(
    session: &AuthSession,
    play: &Outgoing,
    install: &[u8; 16],
    clock_id: u64,
    device_id: &str,
) -> Sent {
    let Ok(token) = session.token().await else { return Sent::Later };
    let client = stopify_core::proxy::client_builder()
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::none())
        .default_headers(reqwest::header::HeaderMap::from_iter([(
            reqwest::header::HeaderName::from_static("app-platform"),
            HeaderValue::from_static("Win32"),
        )]))
        .user_agent(stopify_core::client::SPOTIFY_USER_AGENT)
        .build();
    let Ok(http) = client else { return Sent::Later };
    let request = |request: reqwest::RequestBuilder, body| {
        request
            .bearer_auth(&token)
            .header("Content-Type", "application/x-protobuf")
            .header("Accept", "application/x-protobuf")
            .body(body)
            .send()
    };
    let history = request(http.post(URL), play.body(install, clock_id, device_id));
    let social = request(http.put(format!("{PRESENCE}{}", play.user)), presence_body(&play.report));
    let revision = request(http.post(RESUME), resume_body(&play.report));
    let (history, social, revision) = tokio::join!(history, social, revision);
    report_http("History HTTP", &history);
    report_http("Presence HTTP", &social);
    report_http("Resume HTTP", &revision);
    let status = history.ok().map(|r| r.status().as_u16());
    if status == Some(401) {
        let _ = session.refresh_after_unauthorized(&token).await;
    }
    outcome(status)
}

fn report_http(event: &'static str, result: &reqwest::Result<reqwest::Response>) {
    match result {
        Ok(r) if r.status().is_success() => {}
        Ok(r) => {
            #[cfg(not(test))]
            super::diagnostic(event, r.status().as_u16() as u64);
            #[cfg(test)]
            let _ = (event, r);
        }
        Err(_) => {
            #[cfg(not(test))]
            super::diagnostic(event, 0);
            #[cfg(test)]
            let _ = event;
        }
    }
}

fn event_body(
    name: &str,
    data: &[u8],
    r: &PlayReport,
    install: &[u8; 16],
    clock_id: u64,
    sequence_id: &[u8],
    sequence: u64,
) -> Vec<u8> {
    let mut env = Vec::new();
    put_str(&mut env, 2, name);
    ctx(&mut env, "message", data);
    let mut client = Vec::new();
    put_bytes(&mut client, 1, &CLIENT_ID);
    ctx(&mut env, "context_client_id", &client);
    let mut inst = Vec::new();
    put_bytes(&mut inst, 1, install);
    ctx(&mut env, "context_installation_id", &inst);
    ctx(&mut env, "context_application_desktop", &app_desktop());
    ctx(&mut env, "context_device_desktop", &device_desktop());
    let (_, mono_end) = monotonic_span(r);
    let mut clock = Vec::new();
    put_varint_field(&mut clock, 1, clock_id.max(1));
    put_varint_field(&mut clock, 2, mono_end);
    ctx(&mut env, "context_monotonic_clock", &clock);
    let mut sdk = Vec::new();
    put_str(
        &mut sdk,
        1,
        "0.9.4-rl-essopt-loginsend-onlinesend-bcdsend-heartbeat300.0s/30.0s-modern-payload125kB-batch100",
    );
    put_str(&mut sdk, 2, "cpp");
    ctx(&mut env, "context_sdk", &sdk);
    ctx(&mut env, "context_client_context_id", &[]);
    let mut time = Vec::new();
    put_varint_field(&mut time, 1, r.end_ms);
    ctx(&mut env, "context_time", &time);
    put_bytes(&mut env, 4, sequence_id);
    put_varint_field(&mut env, 5, sequence);
    env
}

fn presence_body(r: &PlayReport) -> Vec<u8> {
    let mut track = Vec::new();
    put_str(&mut track, 1, &r.track_uri);
    put_str(&mut track, 2, &r.context_uri);
    put_varint_field(&mut track, 5, r.context_index as u64);
    let mut state = Vec::new();
    put_bytes(&mut state, 6, &track);
    state
}

fn resume_body(r: &PlayReport) -> Vec<u8> {
    let mut snapshot = Vec::new();
    put_str(&mut snapshot, 6, &r.track_uri);
    let mut revision = Vec::new();
    put_bytes(&mut revision, 2, &snapshot);
    let mut created = Vec::new();
    put_varint_field(&mut created, 1, r.end_ms / 1000);
    put_varint_field(&mut created, 2, (r.end_ms % 1000) * 1_000_000);
    put_bytes(&mut revision, 3, &created);
    let mut body = Vec::new();
    put_str(&mut body, 2, "spotify:list:play-history:v1");
    put_bytes(&mut body, 4, &revision);
    body
}

fn app_desktop() -> Vec<u8> {
    let mut v = Vec::new();
    put_str(&mut v, 1, stopify_core::client::SPOTIFY_DESKTOP_VERSION);
    put_varint_field(&mut v, 2, 0);
    put_bytes(&mut v, 3, &APP_ID);
    v
}

fn device_desktop() -> Vec<u8> {
    let mut v = Vec::new();
    put_str(
        &mut v,
        1,
        if cfg!(windows) {
            "windows"
        } else if cfg!(target_os = "macos") {
            "macos"
        } else {
            "linux"
        },
    );
    put_str(&mut v, 2, super::device_name());
    put_str(&mut v, 3, "PC");
    put_str(&mut v, 4, "");
    put_str(&mut v, 5, "");
    v
}

fn monotonic_span(r: &PlayReport) -> (u64, u64) {
    let dur = r.duration_ms.max(1);
    if r.mono_end_ms > r.mono_start_ms {
        (r.mono_start_ms, r.mono_end_ms)
    } else {
        let start = 1_000;
        (start, start.saturating_add(dur))
    }
}

fn base62_id(bytes: &[u8; 16]) -> String {
    const ALPHABET: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let mut n = u128::from_be_bytes(*bytes);
    let mut out = [b'0'; 22];
    for slot in out.iter_mut().rev() {
        *slot = ALPHABET[(n % 62) as usize];
        n /= 62;
    }
    String::from_utf8(out.to_vec()).unwrap_or_default()
}

fn session_play_id(playback: &[u8; 16], stream: &[u8; 16]) -> String {
    let mut out = String::with_capacity(40);
    out.push_str("ssp~");
    out.push_str(&hex(playback));
    out.push_str(&hex(&stream[..2]));
    out
}

fn core_data(
    r: &PlayReport,
    device_id: &str,
    playback_id: &[u8; 16],
    stream_id: &[u8; 16],
    trace_id: &[u8; 16],
) -> Vec<u8> {
    let dur = r.duration_ms.max(1);
    let track_dur = r.track_duration_ms.max(dur);
    let start_pos = r.start_pos_ms.min(track_dur);
    let end_pos = if r.end_pos_ms > start_pos {
        r.end_pos_ms.min(track_dur)
    } else {
        start_pos.saturating_add(dur).min(track_dur)
    };
    let start = r.start_ms;
    let end = r.end_ms;
    let (mono_start, mono_end) = monotonic_span(r);
    let reason_start = if r.reason_start.is_empty() { "playbtn" } else { &r.reason_start };
    let reason_end = if r.reason_end.is_empty() { "trackdone" } else { &r.reason_end };
    let bitrate = if r.bitrate.is_empty() { "Vorbis 160 kbps" } else { &r.bitrate };
    let session_id = base62_id(trace_id);
    let ssp = session_play_id(playback_id, stream_id);
    let mut d = Vec::new();
    put_bytes(&mut d, 1, playback_id);
    put_varint_field(&mut d, 2, start_pos);
    put_varint_field(&mut d, 3, end_pos);
    put_varint_field(&mut d, 4, dur);
    put_str(&mut d, 5, reason_start);
    put_str(&mut d, 6, reason_end);
    put_fixed64(&mut d, 7, 1.0f64.to_bits());
    put_varint_field(&mut d, 8, start);
    put_varint_field(&mut d, 9, end);
    put_varint_field(&mut d, 10, 0);
    put_varint_field(&mut d, 11, 0);
    put_varint_field(&mut d, 12, 0);
    put_str(&mut d, 13, "audio");
    put_varint_field(&mut d, 14, 6_007_200_000_000_000);
    put_str(&mut d, 15, &r.track_uri);
    put_varint_field(&mut d, 16, mono_start);
    put_varint_field(&mut d, 17, mono_end);
    put_varint_field(&mut d, 18, 1);
    put_str(&mut d, 19, "context");
    put_str(&mut d, 20, "boombox");
    put_str(&mut d, 21, "");
    put_bytes(&mut d, 22, stream_id);
    put_str(&mut d, 23, "");
    put_str(&mut d, 24, "");
    put_str(&mut d, 25, &r.context_uri);
    put_varint_field(&mut d, 26, start);
    put_varint_field(&mut d, 27, end);
    put_varint_field(&mut d, 28, 0);
    put_varint_field(&mut d, 30, 0);
    put_str(&mut d, 31, "unknown");
    put_varint_field(&mut d, 33, dur);
    put_varint_field(&mut d, 34, track_dur);
    put_varint_field(&mut d, 36, 0);
    put_bytes(&mut d, 38, trace_id);
    put_str(&mut d, 39, "list-player");
    put_str(&mut d, 40, &r.context_uri);
    put_str(&mut d, 43, "speaker");
    put_str(&mut d, 44, "unknown");
    for f in [45, 46, 47, 48, 50, 51, 54] {
        put_varint_field(&mut d, f, 0);
    }
    put_str(&mut d, 56, bitrate);
    put_str(&mut d, 58, "none");
    put_str(&mut d, 59, "app_integration");
    put_str(&mut d, 62, "partner_api_client");
    put_str(&mut d, 63, "partner_api_client");
    put_str(&mut d, 64, &session_id);
    put_str(&mut d, 65, &ssp);
    put_str(&mut d, 66, "");
    put_str(&mut d, 67, "");
    put_varint_field(&mut d, 70, 1);
    put_varint_field(&mut d, 71, 0);
    put_varint_field(&mut d, 72, 1);
    put_varint_field(&mut d, 73, start);
    for f in [74, 76, 77, 78] {
        put_varint_field(&mut d, f, 0);
    }
    put_str(&mut d, 79, "spotify");
    put_str(&mut d, 80, "PC desktop");
    put_str(&mut d, 81, "computer");
    put_str(&mut d, 82, "");
    put_str(&mut d, 84, "local");
    put_str(&mut d, 87, reason_end);
    put_str(&mut d, 88, device_id);
    d
}

fn stream_data(
    r: &PlayReport,
    device_id: &str,
    playback_id: &[u8; 16],
    stream_id: &[u8; 16],
    trace_id: &[u8; 16],
) -> Vec<u8> {
    let dur = r.duration_ms.max(1);
    let track_dur = r.track_duration_ms.max(dur);
    let start = r.start_ms;
    let end = r.end_ms;
    let reason_start = if r.reason_start.is_empty() { "playbtn" } else { &r.reason_start };
    let reason_end = if r.reason_end.is_empty() { "trackdone" } else { &r.reason_end };
    let bitrate = if r.bitrate.is_empty() { "Vorbis 160 kbps" } else { &r.bitrate };
    let session_id = base62_id(trace_id);
    let ssp = session_play_id(playback_id, stream_id);
    let mut d = Vec::new();
    put_bytes(&mut d, 1, playback_id);
    put_str(&mut d, 2, "");
    put_str(&mut d, 3, "");
    put_str(&mut d, 4, "");
    put_str(&mut d, 5, "audio");
    put_str(&mut d, 9, "partner_api_client");
    put_str(&mut d, 10, reason_start);
    put_str(&mut d, 11, "partner_api_client");
    put_str(&mut d, 12, reason_end);
    put_varint_field(&mut d, 13, start);
    put_varint_field(&mut d, 14, dur);
    put_varint_field(&mut d, 15, track_dur);
    for f in [16, 17, 19, 20] {
        put_varint_field(&mut d, f, 0);
    }
    put_varint_field(&mut d, 21, if r.shuffle { 1 } else { 0 });
    put_str(&mut d, 22, bitrate);
    put_str(&mut d, 23, &r.context_uri);
    put_str(&mut d, 24, &r.track_uri);
    put_str(&mut d, 25, "");
    put_varint_field(&mut d, 26, 0);
    put_varint_field(&mut d, 27, 0);
    put_str(&mut d, 28, "context");
    put_str(&mut d, 29, "app_integration");
    put_str(&mut d, 32, "none");
    put_str(&mut d, 34, "");
    put_str(&mut d, 35, "");
    put_varint_field(&mut d, 37, 6_007_200_000_000_000);
    put_str(&mut d, 38, "full");
    put_varint_field(&mut d, 39, 1);
    put_varint_field(&mut d, 40, 0);
    put_varint_field(&mut d, 42, 0);
    put_varint_field(&mut d, 43, 0);
    put_str(&mut d, 44, "local");
    put_str(&mut d, 45, "boombox");
    put_varint_field(&mut d, 46, 0);
    put_str(&mut d, 47, "");
    put_str(&mut d, 48, &ssp);
    put_str(&mut d, 49, "");
    put_str(&mut d, 52, "");
    put_bytes(&mut d, 53, stream_id);
    put_varint_field(&mut d, 54, 0);
    put_varint_field(&mut d, 55, 1);
    put_varint_field(&mut d, 56, end);
    put_varint_field(&mut d, 57, 0);
    put_str(&mut d, 59, &session_id);
    put_str(&mut d, 61, "");
    put_str(&mut d, 64, "");
    put_varint_field(&mut d, 67, 0);
    put_str(&mut d, 69, "boombox");
    put_bytes(&mut d, 70, trace_id);
    put_str(&mut d, 71, "list-player");
    put_str(&mut d, 75, "speaker");
    put_str(&mut d, 76, "unknown");
    put_str(&mut d, 77, &r.context_uri);
    put_str(&mut d, 78, "spotify");
    put_str(&mut d, 79, "PC desktop");
    put_str(&mut d, 80, "computer");
    put_str(&mut d, 82, device_id);
    d
}

fn ctx(out: &mut Vec<u8>, name: &str, data: &[u8]) {
    let mut f = Vec::new();
    put_str(&mut f, 1, name);
    put_bytes(&mut f, 2, data);
    put_bytes(out, 3, &f);
}

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let mut b = (v & 0x7f) as u8;
        v >>= 7;
        if v != 0 {
            b |= 0x80;
        }
        out.push(b);
        if v == 0 {
            break;
        }
    }
}

fn put_key(out: &mut Vec<u8>, field: u32, wire: u8) {
    put_varint(out, ((field as u64) << 3) | wire as u64);
}

fn put_varint_field(out: &mut Vec<u8>, field: u32, v: u64) {
    put_key(out, field, 0);
    put_varint(out, v);
}

fn put_bytes(out: &mut Vec<u8>, field: u32, data: &[u8]) {
    put_key(out, field, 2);
    put_varint(out, data.len() as u64);
    out.extend_from_slice(data);
}

fn put_str(out: &mut Vec<u8>, field: u32, s: &str) {
    put_bytes(out, field, s.as_bytes());
}

fn put_fixed64(out: &mut Vec<u8>, field: u32, v: u64) {
    put_key(out, field, 1);
    out.extend_from_slice(&v.to_le_bytes());
}

fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

fn decode_hex16(s: &str) -> Option<[u8; 16]> {
    if s.len() != 32 {
        return None;
    }
    let mut out = [0u8; 16];
    for i in 0..16 {
        out[i] = u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_report(track_uri: &str, context_uri: &str, context_index: u32, start_ms: u64, end_ms: u64, duration_ms: u64) -> PlayReport {
        PlayReport {
            track_uri: track_uri.into(),
            context_uri: context_uri.into(),
            context_index,
            shuffle: false,
            start_ms,
            end_ms,
            duration_ms,
            track_duration_ms: duration_ms,
            start_pos_ms: 0,
            end_pos_ms: duration_ms,
            mono_start_ms: 1_000,
            mono_end_ms: 1_000 + duration_ms,
            reason_start: "playbtn".into(),
            reason_end: "trackdone".into(),
            bitrate: "Vorbis 160 kbps".into(),
        }
    }

    #[test]
    fn resume_body_matches_spotify_layout() {
        let report = sample_report(
            "spotify:track:3FZoov0ORtnr8TznSNI1y2",
            "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M",
            0,
            0,
            1_797_933_862_889,
            198_840,
        );
        assert_eq!(
            hex(&resume_body(&report)),
            "121c73706f746966793a6c6973743a706c61792d686973746f72793a763122361226322473706f746966793a747261636b3a33465a6f6f76304f52746e7238547a6e534e493179321a0c08a696a9d90610c0a0f4a703"
        );
    }

    #[test]
    fn presence_body_keeps_track_fields() {
        let report = sample_report(
            "spotify:track:3FZoov0ORtnr8TznSNI1y2",
            "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M",
            4,
            0,
            1_797_933_862_889,
            198_840,
        );
        let body = presence_body(&report);
        assert!(body
            .windows(report.track_uri.len())
            .any(|w| w == report.track_uri.as_bytes()));
        assert!(body
            .windows(report.context_uri.len())
            .any(|w| w == report.context_uri.as_bytes()));
    }

    fn playing_state(uri: &str, duration_ms: u64, playing: bool, paused: bool) -> PlayerState {
        PlayerState {
            now_playing: Some(Track {
                uri: uri.into(),
                duration_ms,
                ..Default::default()
            }),
            context_uri: "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M".into(),
            duration_ms,
            playing,
            paused,
            ..Default::default()
        }
    }

    #[test]
    fn unsent_plays_wait_on_disk_with_their_numbers() {
        let dir = std::env::temp_dir().join(format!("stopify-outbox-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let play = |n: u64| sample_report(&format!("spotify:track:{n}"), "spotify:album:a", 0, n, n * 1000, 40_000);
        let mut outbox = Outbox::open(dir.clone());
        outbox.add(play(1), "mira".into());
        outbox.add(play(2), "other".into());
        outbox.add(play(3), "mira".into());
        let first = outbox.next("mira", 5_000).unwrap();
        let body = first.body(&outbox.install, 1, "device");
        // The app was closed before an answer came.
        let mut outbox = Outbox::open(dir.clone());
        let again = outbox.next("mira", 5_000).unwrap();
        assert_eq!((&again.report, again.body(&outbox.install, 1, "device") == body), (&play(1), true), "the same play, not a second one");
        outbox.done(again.sequence);
        let third = outbox.next("mira", 5_000).unwrap();
        assert_eq!((third.report.clone(), third.sequence), (play(3), first.sequence + 4));
        outbox.done(third.sequence);
        assert!(outbox.next("mira", 5_000).is_none() && outbox.next("other", 5_000).is_some());
        assert!(outbox.next("other", KEEP_MS + 2_001).is_none(), "too old to count");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn natural_finish_reports_trackdone_and_monotonic_span() {
        let mut tracker = PlayTracker::new();
        let t0 = Instant::now();
        let a = "spotify:track:3FZoov0ORtnr8TznSNI1y2";
        let b = "spotify:track:3zOYmiNOuyDL0ClxJcEJ0T";
        let mut s1 = playing_state(a, 180_000, true, false);
        s1.playback_generation = 1;
        assert!(tracker.observe(&s1, t0, 1_000).is_none());
        let t1 = t0 + Duration::from_secs(180);
        let mut s2 = playing_state(b, 200_000, true, false);
        s2.finished_serial = 1;
        s2.playback_generation = 2;
        let report = tracker.observe(&s2, t1, 181_000).expect("natural completion should report");
        assert_eq!(report.reason_end, "trackdone");
        assert_eq!(report.duration_ms, 180_000);
        assert_eq!(report.track_duration_ms, 180_000);
        assert_eq!(report.mono_end_ms - report.mono_start_ms, 180_000);
        let body = core_data(&report, "dev", &[1; 16], &[2; 16], &[3; 16]);
        assert!(body.windows(b"trackdone".len()).any(|w| w == b"trackdone"));
        assert!(!body.windows(b"fwdbtn".len()).any(|w| w == b"fwdbtn"));
    }

    #[test]
    fn replaying_same_track_reports_previous_play() {
        let mut tracker = PlayTracker::new();
        let t0 = Instant::now();
        let a = "spotify:track:3FZoov0ORtnr8TznSNI1y2";
        let mut s1 = playing_state(a, 180_000, true, false);
        s1.playback_generation = 1;
        assert!(tracker.observe(&s1, t0, 1_000).is_none());
        let t1 = t0 + Duration::from_secs(45);
        let mut s2 = playing_state(a, 180_000, true, false);
        s2.playback_generation = 2;
        let report = tracker.observe(&s2, t1, 46_000).expect("replaying same track should emit report");
        assert_eq!(report.track_uri, a);
        assert_eq!(report.duration_ms, 45_000);
    }

    #[test]
    fn only_what_may_work_later_is_sent_again() {
        assert_eq!([Some(200), Some(202)].map(outcome), [Sent::Done; 2]);
        assert_eq!([None, Some(401), Some(429), Some(503)].map(outcome), [Sent::Later; 4]);
        assert_eq!(outcome(Some(400)), Sent::Refused);
        assert_eq!([1, 2, 3, 50].map(|n| wait_after(n).as_secs()), [15, 30, 60, 600]);
    }

    #[test]
    fn paused_track_after_threshold_still_reports_on_switch() {
        let mut tracker = PlayTracker::new();
        let t0 = Instant::now();
        let a = "spotify:track:3FZoov0ORtnr8TznSNI1y2";
        let b = "spotify:track:3zOYmiNOuyDL0ClxJcEJ0T";
        assert!(tracker.observe(&playing_state(a, 180_000, true, false), t0, 1_000).is_none());
        let t1 = t0 + Duration::from_secs(35);
        assert!(tracker.observe(&playing_state(a, 180_000, false, true), t1, 36_000).is_none());
        let t2 = t1 + Duration::from_secs(5);
        let report = tracker
            .observe(&playing_state(b, 180_000, true, false), t2, 41_000)
            .expect("should report paused qualifying track");
        assert_eq!(report.track_uri, a);
        assert_eq!(report.duration_ms, 35_000);
    }

    #[test]
    fn paused_track_below_threshold_is_not_reported() {
        let mut tracker = PlayTracker::new();
        let t0 = Instant::now();
        let a = "spotify:track:3FZoov0ORtnr8TznSNI1y2";
        let b = "spotify:track:3zOYmiNOuyDL0ClxJcEJ0T";
        assert!(tracker.observe(&playing_state(a, 180_000, true, false), t0, 1_000).is_none());
        let t1 = t0 + Duration::from_secs(10);
        assert!(tracker.observe(&playing_state(a, 180_000, false, true), t1, 11_000).is_none());
        let t2 = t1 + Duration::from_secs(5);
        assert!(tracker.observe(&playing_state(b, 180_000, true, false), t2, 16_000).is_none());
    }

    #[test]
    fn finish_reports_once_for_in_progress_qualifying_track() {
        let mut tracker = PlayTracker::new();
        let t0 = Instant::now();
        let a = "spotify:track:3FZoov0ORtnr8TznSNI1y2";
        assert!(tracker.observe(&playing_state(a, 180_000, true, false), t0, 1_000).is_none());
        let t1 = t0 + Duration::from_secs(32);
        let report = tracker
            .finish(t1, 33_000)
            .expect("finish should emit qualifying track");
        assert_eq!(report.track_uri, a);
        assert_eq!(report.duration_ms, 32_000);
        assert!(tracker.finish(t1 + Duration::from_secs(5), 38_000).is_none());
    }
}
