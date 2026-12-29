//! What this computer and the panel say to each other about a recording.
//!
//! The panel is asked once a visit has begun, and it answers whether this visit is recorded.
//! The film then goes to the panel in parts, always in order. A part that did not arrive is
//! sent again.

use super::recorder::Settings;
use hbb_common::{
    anyhow::Context, bail, bytes::Bytes, config::Config, log,
    sodiumoxide::crypto::auth::hmacsha256::State, ResultType,
};
use reqwest::blocking::Client;
use serde_derive::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
    },
    thread,
    time::{Duration, Instant},
};

const START: &str = "/api/recording";
const PART: &str = "/api/recording/part";
const START_TIMEOUT: Duration = Duration::from_secs(20);
const PART_TIMEOUT: Duration = Duration::from_secs(120);
/// In seconds. How long to wait after a part that did not arrive.
const PAUSES: [u64; 6] = [1, 2, 5, 10, 20, 30];
/// After the end of a film the rest of it is not kept for longer than this.
const GIVE_UP: Duration = Duration::from_secs(10 * 60);
/// So many bytes may wait here when the panel does not answer.
const ROOM: usize = 64 * 1024 * 1024;

/// How many films are still on their way to the panel.
static UPLOADS: AtomicUsize = AtomicUsize::new(0);

pub fn is_busy() -> bool {
    UPLOADS.load(Ordering::SeqCst) > 0
}

/// The answer to the question whether a visit is recorded.
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Answer {
    /// "yes", "no", or "wait" when the panel does not know this visit yet.
    pub record: String,
    /// Opens the door for the parts of this film only.
    pub key: String,
    /// The number of the next part. After a short break of the network a film goes on.
    pub part: u32,
    /// The time of the film now, where it has ended so far, and its size. Only when it goes on.
    pub offset_ms: i64,
    pub until_ms: i64,
    pub width: usize,
    pub height: usize,
    /// When to ask again after a "no". Somebody may switch the recording on.
    pub again_s: u64,
    pub film: Settings,
}

impl Default for Answer {
    fn default() -> Self {
        Self {
            record: String::new(),
            key: String::new(),
            part: 1,
            offset_ms: 0,
            until_ms: 0,
            width: 0,
            height: 0,
            again_s: 60,
            film: Settings::default(),
        }
    }
}

impl Answer {
    fn read(answer: &str) -> ResultType<Self> {
        let answer: Value = serde_json::from_str(answer).context("The panel did not answer")?;
        if let Some(error) = answer.get("error") {
            bail!("The panel said: {error}");
        }
        if answer.get("record").is_none() {
            bail!("The panel knows nothing about recordings");
        }
        Ok(serde_json::from_value(answer)?)
    }
}

/// What came of a part.
#[derive(Debug, PartialEq)]
enum Sent {
    Taken,
    /// The panel does not want any more of this film.
    Stop(String),
    /// It did not arrive.
    Again(String),
}

impl Sent {
    fn read(status: u16, answer: &str) -> Self {
        let answer: Value = serde_json::from_str(answer).unwrap_or_default();
        if answer.get("ok") == Some(&json!(true)) {
            return Self::Taken;
        }
        if let Some(why) = answer.get("stop") {
            return Self::Stop(format!("The panel said: {why}"));
        }
        let why = format!("The panel answered {status}");
        match status {
            403 | 404 | 410 | 413 => Self::Stop(why),
            _ => Self::Again(why),
        }
    }
}

/// The panel this computer belongs to.
#[derive(Clone)]
pub struct Panel {
    client: Client,
    server: String,
    id: String,
}

impl Panel {
    /// Nothing when this computer has no panel of its own.
    pub fn find() -> ResultType<Option<Self>> {
        let server = crate::common::get_api_server(
            Config::get_option("api-server"),
            Config::get_option("custom-rendezvous-server"),
        );
        if server.is_empty() || crate::common::is_public(&server) {
            return Ok(None);
        }
        let start = format!("{server}{START}");
        // The other client may take a wrong certificate. That is only good for a test at home.
        let client = if server.starts_with("https://") {
            crate::hbbs_http::create_http_client_with_url_strict(&start)?
        } else {
            crate::hbbs_http::create_http_client_with_url(&start)
        };
        Ok(Some(Self {
            client,
            server,
            id: Config::get_id(),
        }))
    }

    /// Asks whether this visit is recorded.
    pub fn ask(&self, connection: i32, session: u64) -> ResultType<Answer> {
        let code = crate::soni_access::code().unwrap_or_default();
        let question = json!({
            "id": self.id,
            "uuid": crate::encode64(hbb_common::get_uuid()),
            "conn_id": connection,
            // As text, because the panel has no whole numbers of this size.
            "session_id": session.to_string(),
            "proof": proof(&code, &self.id, connection),
            "build": crate::updater::soni::BUILD,
        });
        let answer = self
            .client
            .post(format!("{}{START}", self.server))
            .timeout(START_TIMEOUT)
            .header("Content-Type", "application/json")
            .body(question.to_string())
            .send()?
            .text()?;
        Answer::read(&answer)
    }

    /// `age` is how long ago the film began, so that the panel knows the time of day.
    fn send(&self, key: &str, age: i64, part: Bytes) -> Sent {
        let answer = self
            .client
            .post(format!("{}{PART}", self.server))
            .timeout(PART_TIMEOUT)
            .header("Content-Type", "application/octet-stream")
            .header("X-Recording-Key", key)
            .header("X-Recording-Age", age.to_string())
            .body(part)
            .send();
        match answer {
            Ok(answer) => {
                let status = answer.status().as_u16();
                Sent::read(status, &answer.text().unwrap_or_default())
            }
            Err(err) => Sent::Again(format!("{err:#}")),
        }
    }
}

/// Only this computer and the panel know the access code. So nobody else can hand in a film
/// that looks like one of this computer.
fn proof(code: &str, id: &str, connection: i32) -> String {
    let mut state = State::init(code.as_bytes());
    state.update(format!("soni-recording\n{id}\n{connection}").as_bytes());
    hex::encode(state.finalize())
}

/// The way of one film to the panel. A thread of its own sends the parts, so that a slow
/// network does not hold up the filming.
pub struct Upload {
    line: Arc<Line>,
}

impl Upload {
    /// `age` tells how long ago the film began.
    pub fn start(
        panel: Panel,
        key: String,
        age: impl Fn() -> i64 + Send + 'static,
    ) -> ResultType<Self> {
        let line = Arc::new(Line::default());
        let theirs = Arc::clone(&line);
        let busy = Busy::new();
        thread::Builder::new()
            .name("soni-upload".to_owned())
            .spawn(move || {
                let _busy = busy;
                hand_over(&theirs, |part| panel.send(&key, age(), part), thread::sleep);
            })?;
        Ok(Self { line })
    }

    pub fn send(&self, part: Vec<u8>) {
        self.line.add(part.into());
    }

    /// False when so much waits already that the filming has to rest.
    pub fn has_room(&self) -> bool {
        self.line.state().bytes < ROOM
    }

    /// True when the panel does not want any more of this film.
    pub fn is_stopped(&self) -> bool {
        self.line.state().stopped
    }
}

impl Drop for Upload {
    /// No more parts will come. What waits is still sent.
    fn drop(&mut self) {
        self.line.state().closed.get_or_insert_with(Instant::now);
        self.line.changed.notify_all();
    }
}

struct Busy;

impl Busy {
    fn new() -> Self {
        UPLOADS.fetch_add(1, Ordering::SeqCst);
        Self
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        UPLOADS.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The parts that wait for the panel.
#[derive(Default)]
struct Line {
    state: Mutex<Waiting>,
    changed: Condvar,
}

#[derive(Default)]
struct Waiting {
    parts: VecDeque<Bytes>,
    bytes: usize,
    closed: Option<Instant>,
    stopped: bool,
}

impl Line {
    fn state(&self) -> MutexGuard<'_, Waiting> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add(&self, part: Bytes) {
        let mut state = self.state();
        if !state.stopped {
            state.bytes += part.len();
            state.parts.push_back(part);
            self.changed.notify_all();
        }
    }

    /// The first part in the line, or nothing when the film is over and all of it was sent.
    fn first(&self) -> Option<Bytes> {
        let mut state = self.state();
        loop {
            if let Some(part) = state.parts.front() {
                return Some(part.clone());
            }
            if state.closed.is_some() {
                return None;
            }
            state = self.changed.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn remove_first(&self) {
        let mut state = self.state();
        if let Some(part) = state.parts.pop_front() {
            state.bytes = state.bytes.saturating_sub(part.len());
        }
    }

    fn stop(&self) {
        let mut state = self.state();
        state.stopped = true;
        state.parts.clear();
        state.bytes = 0;
    }

    fn is_too_late(&self) -> bool {
        self.state().closed.map_or(false, |closed| closed.elapsed() > GIVE_UP)
    }
}

fn hand_over(line: &Line, send: impl Fn(Bytes) -> Sent, rest: impl Fn(Duration)) {
    let mut problems = 0;
    while let Some(part) = line.first() {
        match send(part) {
            Sent::Taken => {
                line.remove_first();
                problems = 0;
            }
            Sent::Stop(why) => {
                log::info!("The recording of a visit stops. {why}");
                return line.stop();
            }
            Sent::Again(why) if line.is_too_late() => {
                log::warn!("The end of a recording did not reach the panel: {why}");
                return line.stop();
            }
            Sent::Again(why) => {
                if problems == 0 {
                    log::warn!("A part of a recording did not reach the panel: {why}");
                }
                rest(Duration::from_secs(pause_after(problems)));
                problems += 1;
            }
        }
    }
}

fn pause_after(problems: usize) -> u64 {
    PAUSES[problems.min(PAUSES.len() - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    // The panel works out the same value:
    // hash_hmac('sha256', "soni-recording\n$id\n$connection", $code).
    #[test]
    fn the_proof_is_the_one_of_the_panel() {
        assert_eq!(
            proof("abcdefgh2345", "123456789", 1001),
            "3ba32a6310018551e65037f067825695aec336f1d733f337208b834773f232a8"
        );
        assert_ne!(proof("", "1", 1), proof("a", "1", 1));
    }

    #[test]
    fn the_panel_says_yes_no_or_wait() {
        let no = Answer::read(r#"{"record":"no"}"#).unwrap();
        assert_eq!((no.record.as_str(), no.again_s, no.part), ("no", 60, 1));
        let yes = r#"{"record":"yes","key":"k","part":7,"offset_ms":90000,"until_ms":80000,
            "width":1280,"height":720,"film":{"level":50},"later":[1]}"#;
        let yes = Answer::read(yes).unwrap();
        assert_eq!((yes.key.as_str(), yes.part), ("k", 7));
        assert_eq!((yes.offset_ms, yes.until_ms), (90_000, 80_000));
        assert_eq!((yes.width, yes.height), (1280, 720));
        assert_eq!((yes.film.level, yes.film.every_ms), (50, 250));
    }

    #[test]
    fn an_answer_that_is_none_is_a_problem() {
        for answer in [
            "",
            "Not found",
            "[]",
            "{}",
            r#"{"error":"Unknown computer"}"#,
            r#"{"record":"yes","part":-1}"#,
        ] {
            assert!(Answer::read(answer).is_err(), "{answer}");
        }
    }

    #[test]
    fn only_a_clear_answer_ends_a_film() {
        assert_eq!(Sent::read(200, r#"{"ok":true}"#), Sent::Taken);
        assert!(matches!(Sent::read(200, r#"{"stop":"full"}"#), Sent::Stop(_)));
        for status in [403, 404, 410, 413] {
            assert!(matches!(Sent::read(status, "x"), Sent::Stop(_)));
        }
        for status in [200, 302, 408, 429, 500, 502, 503, 521] {
            assert!(matches!(Sent::read(status, "<html>"), Sent::Again(_)));
        }
        assert!(matches!(Sent::read(200, r#"{"ok":false}"#), Sent::Again(_)));
    }

    fn line_of(parts: &[&'static [u8]]) -> Line {
        let line = Line::default();
        for part in parts {
            line.add(Bytes::from_static(part));
        }
        line.state().closed = Some(Instant::now());
        line
    }

    #[test]
    fn all_parts_arrive_in_order() {
        let line = line_of(&[b"one", b"two", b"three"]);
        let (tries, arrived, rests) = (RefCell::new(0), RefCell::new(vec![]), RefCell::new(vec![]));
        let send = |part: Bytes| {
            *tries.borrow_mut() += 1;
            // Every part but the first needs a second try, and the third one a few more.
            if [2, 4, 5, 6, 7, 8, 9, 10].contains(&*tries.borrow()) {
                return Sent::Again("no network".to_owned());
            }
            arrived.borrow_mut().push(part);
            Sent::Taken
        };
        hand_over(&line, send, |time| rests.borrow_mut().push(time.as_secs()));
        assert_eq!(arrived.into_inner(), ["one", "two", "three"]);
        assert_eq!(rests.into_inner(), [1, 1, 2, 5, 10, 20, 30, 30]);
        assert_eq!(line.state().bytes, 0);
        assert!(!line.state().stopped);
    }

    #[test]
    fn nothing_is_sent_after_a_stop() {
        let line = line_of(&[b"one", b"two"]);
        let tries = RefCell::new(0);
        let send = |_| {
            *tries.borrow_mut() += 1;
            Sent::Stop("full".to_owned())
        };
        hand_over(&line, send, |_| ());
        assert_eq!(tries.into_inner(), 1);
        line.add(Bytes::from_static(b"three"));
        assert!(line.state().stopped && line.state().parts.is_empty());
        assert_eq!(line.state().bytes, 0);
    }

    #[test]
    fn the_thread_ends_with_the_film() {
        let line = Arc::new(Line::default());
        let upload = Upload { line: line.clone() };
        let theirs = line.clone();
        let work = thread::spawn(move || {
            let arrived = RefCell::new(vec![]);
            let send = |part| {
                arrived.borrow_mut().push(part);
                Sent::Taken
            };
            hand_over(&theirs, send, |_| ());
            arrived.into_inner()
        });
        upload.send(b"one".to_vec());
        assert!(upload.has_room() && !upload.is_stopped());
        upload.send(b"two".to_vec());
        drop(upload);
        assert_eq!(work.join().unwrap(), ["one", "two"]);
    }

    #[test]
    fn a_full_line_says_so() {
        let line = Arc::new(Line::default());
        let upload = Upload { line: line.clone() };
        upload.send(vec![0; ROOM]);
        assert!(!upload.has_room());
        line.remove_first();
        assert!(upload.has_room());
    }
}
