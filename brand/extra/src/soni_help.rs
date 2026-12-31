//! "Ask for help" and "Let a coworker in": two things that the person at this computer does
//! in the window of the app. The console keeps both lists. This computer asks it, shows the
//! answer in that window, and watches the door for the coworker.
//!
//! The way in for a coworker is a word that this computer makes up at the moment somebody here
//! agrees. The console gets it once and lets only that coworker use it. It opens the door for
//! one visit and for an hour at most. The word and the sentence of a request stay in memory:
//! neither is written into a file or into the log.
//!
//! Two people belong to it, one here and one over there. So nobody is let in while somebody
//! is connected already: that click could come from the other side.

use crate::ipc::Data;
use hbb_common::{
    config::Config,
    log,
    rand::{distributions::Alphanumeric, Rng},
    timeout,
    tokio::{self, time::Duration},
};
use serde_json::{json, Value};
use std::{
    sync::{Mutex, MutexGuard},
    time::Instant,
};

/// A coworker stays for an hour at most, counted from the moment somebody agreed.
const STAY: Duration = Duration::from_secs(60 * 60);
/// A visit that broke off may come back for so long. After that it was the one visit.
const BREAK: Duration = Duration::from_secs(120);
/// So long the console may not know a coworker who was let in just now.
const FRESH: Duration = Duration::from_secs(20);
/// The window asks every few seconds. So long after the last time it counts as open.
const OPEN: Duration = Duration::from_secs(10);
/// So long somebody waits in front of the window for the next step of a request.
const PATIENCE: i64 = 15 * 60;
/// So long the console may take for an answer.
const WAIT: u64 = 10_000;

// The app and the browser version of the coworker come back by themselves after an end, except
// when the reason says "manually" or "not allowed" (`check_if_retry` in client.rs).
const HOUR_OVER: &str =
    "The hour is over. Staying longer is not allowed. Somebody at the computer can let you in again.";
const ENDED_HERE: &str = "The visit was ended manually at the computer.";
const ENDED_THERE: &str = "The visit was ended manually in the console.";
const NO_CONSOLE: &str =
    "The console cannot be reached right now. Please check the internet connection of this computer and try it again.";
const BUSY: &str =
    "Somebody is connected to this computer right now. A coworker can be let in after that visit.";

/// The coworker who may come in.
struct Guest {
    /// The number in the list of the console. 0 until the console has answered.
    n: i64,
    name: String,
    word: String,
    since: Instant,
    until: Instant,
    /// The connections that came in with the word and are still open.
    visits: Vec<i32>,
    came: bool,
    /// Since then none of them is open any more.
    left: Option<Instant>,
}

struct Door {
    guest: Option<Guest>,
    /// Somebody looks at the clock while a guest is there.
    watched: bool,
    /// What a coworker reads whose visit was ended by this computer.
    words: Vec<(i32, &'static str)>,
    /// What the console said last about this computer.
    said: Option<(Value, Instant)>,
    /// When the window asked last.
    looked: Option<Instant>,
}

static DOOR: Mutex<Door> = Mutex::new(Door::new());

fn door() -> MutexGuard<'static, Door> {
    DOOR.lock().unwrap_or_else(|broken| broken.into_inner())
}

impl Door {
    const fn new() -> Self {
        Self {
            guest: None,
            watched: false,
            words: Vec::new(),
            said: None,
            looked: None,
        }
    }

    /// Somebody here agreed. The word is good from now on, so that it works as soon as the
    /// console hands it out.
    fn agree(&mut self, word: String, now: Instant) {
        self.guest = Some(Guest {
            n: 0,
            name: String::new(),
            word,
            since: now,
            until: now + STAY,
            visits: Vec::new(),
            came: false,
            left: None,
        });
    }

    /// The console has put the coworker on its list.
    fn listed(&mut self, word: &str, visitor: &Value) -> bool {
        match self.guest.as_mut().filter(|guest| guest.word == word) {
            Some(guest) => {
                guest.n = visitor["n"].as_i64().unwrap_or(0);
                guest.name = visitor["name"].as_str().unwrap_or_default().to_owned();
                guest.n != 0
            }
            None => false,
        }
    }

    fn opens(&mut self, fits: impl Fn(&str) -> bool, visit: i32, now: Instant) -> bool {
        match self.guest.as_mut() {
            Some(guest) if now < guest.until && !guest.is_gone(now) && fits(&guest.word) => {
                if !guest.visits.contains(&visit) {
                    guest.visits.push(visit);
                }
                guest.came = true;
                guest.left = None;
                true
            }
            _ => false,
        }
    }

    fn closed(&mut self, visit: i32, now: Instant) {
        self.words.retain(|(one, _)| *one != visit);
        if let Some(guest) = self.guest.as_mut() {
            if guest.visits.contains(&visit) {
                guest.visits.retain(|one| *one != visit);
                if guest.visits.is_empty() {
                    guest.left = Some(now);
                }
            }
        }
    }

    /// Nobody comes in any more. Returns the connections that have to be closed.
    fn end(&mut self, words: &'static str) -> Vec<i32> {
        let visits = self.guest.take().map(|guest| guest.visits).unwrap_or_default();
        self.words.extend(visits.iter().map(|visit| (*visit, words)));
        visits
    }

    /// Runs every second while a guest is there.
    fn pass(&mut self, now: Instant) -> Vec<i32> {
        match &self.guest {
            Some(guest) if guest.until <= now => self.end(HOUR_OVER),
            Some(guest) if guest.is_gone(now) => self.end(ENDED_HERE),
            _ => Vec::new(),
        }
    }

    /// For the check-in. That it is there at all tells the console that this app can do it.
    fn told(&self) -> Value {
        match &self.guest {
            Some(guest) => json!({"n": guest.n, "in": guest.visits}),
            None => json!({"n": 0, "in": []}),
        }
    }

    fn hear(&mut self, said: Option<&Value>, now: Instant) -> Vec<i32> {
        self.said = said.map(|said| (said.clone(), now));
        let (Some(said), Some(guest)) = (said, self.guest.as_mut()) else {
            return Vec::new();
        };
        let visitor = &said["visitor"];
        if guest.n != 0 && visitor["n"].as_i64() == Some(guest.n) {
            // The console can make the time shorter, never longer.
            let left = visitor["left"].as_i64().unwrap_or(0).clamp(0, STAY.as_secs() as i64);
            guest.until = guest.until.min(now + Duration::from_secs(left as u64));
            return Vec::new();
        }
        if now.duration_since(guest.since) < FRESH {
            return Vec::new();
        }
        let over = guest.until <= now + Duration::from_secs(5);
        self.end(if over { HOUR_OVER } else { ENDED_THERE })
    }

    /// Somebody sits in front of the window and waits for the next step.
    fn hurry(&self, now: Instant) -> bool {
        self.looked.map_or(false, |at| now.duration_since(at) < OPEN)
            && (self.guest.as_ref().map_or(false, |guest| !guest.came)
                || self.said.as_ref().map_or(false, |(said, _)| {
                    let request = &said["request"];
                    matches!(request["state"].as_str(), Some("open") | Some("taken"))
                        && request["ago"].as_i64().unwrap_or(PATIENCE) < PATIENCE
                }))
    }

    /// What the window shows.
    fn state(&self, busy: bool, now: Instant) -> Value {
        let Some((said, at)) = &self.said else {
            return json!({"there": false});
        };
        let since = now.duration_since(*at).as_secs() as i64;
        let mut request = said["request"].clone();
        for name in ["ago", "took"] {
            if let Some(seconds) = request[name].as_i64() {
                request[name] = json!(seconds + since);
            }
        }
        let guest = self.guest.as_ref().filter(|guest| guest.n != 0);
        json!({
            "there": true,
            "ask": said["ask"] == true,
            "let": said["let"] == true,
            "request": request,
            "guest": guest.map(|guest| json!({
                "name": guest.name,
                "left": guest.until.saturating_duration_since(now).as_secs(),
                "here": !guest.visits.is_empty(),
                "came": guest.came,
            })),
            "busy": busy,
        })
    }
}

impl Guest {
    fn is_gone(&self, now: Instant) -> bool {
        self.left.map_or(false, |left| now.duration_since(left) >= BREAK)
    }
}

/// Whether the word that a visitor sent is the one for the coworker who was let in.
pub fn opens(fits: impl Fn(&str) -> bool, visit: i32) -> bool {
    door().opens(fits, visit, Instant::now())
}

pub fn closed(visit: i32) {
    door().closed(visit, Instant::now());
}

/// Why this computer ended a visit, in words for the other screen.
pub fn why(visit: i32) -> Option<&'static str> {
    let door = door();
    let words = door.words.iter().find(|(one, _)| *one == visit);
    words.map(|(_, words)| *words)
}

pub fn told() -> Value {
    door().told()
}

pub fn hear(said: Option<&Value>) {
    let visits = door().hear(said, Instant::now());
    close(visits);
}

pub fn hurry() -> bool {
    door().hurry(Instant::now())
}

fn close(visits: Vec<i32>) {
    if !visits.is_empty() {
        crate::hbbs_http::sync::close(visits);
    }
}

/// Anybody who is connected here, apart from the coworker who was let in.
fn busy() -> bool {
    let visits: Vec<i32> = match crate::server::AUTHED_CONNS.lock() {
        Ok(list) => list.iter().map(|one| one.conn_id).collect(),
        Err(_) => return true,
    };
    let door = door();
    let guests = door.guest.as_ref().map(|guest| guest.visits.as_slice());
    visits.iter().any(|visit| !guests.unwrap_or_default().contains(visit))
}

fn state() -> Value {
    let busy = busy();
    door().state(busy, Instant::now())
}

/// Ends the stay after an hour, also when the console cannot be reached meanwhile.
fn watch() {
    if std::mem::replace(&mut door().watched, true) {
        return;
    }
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_secs(1));
        let visits = {
            let mut door = door();
            if door.guest.is_none() {
                door.watched = false;
                return;
            }
            door.pass(Instant::now())
        };
        close(visits);
    });
}

/// Asks the console. The answer has the state of this computer, or `error` in plain words.
async fn call(what: &str, more: Value) -> Value {
    let server = crate::common::get_api_server(
        Config::get_option("api-server"),
        Config::get_option("custom-rendezvous-server"),
    );
    if server.is_empty() || crate::common::is_public(&server) {
        return problem(NO_CONSOLE);
    }
    let mut question = more;
    question["id"] = json!(Config::get_id());
    question["uuid"] = json!(crate::encode64(hbb_common::get_uuid()));
    question["do"] = json!(what);
    let url = format!("{server}/api/help");
    let answer = match timeout(WAIT, crate::post_request(url, question.to_string(), "")).await {
        Ok(Ok(answer)) => answer,
        Ok(Err(err)) => {
            log::info!("the console was not reached for {what}: {err}");
            return problem(NO_CONSOLE);
        }
        Err(_) => {
            log::info!("the console did not answer in time for {what}");
            return problem(NO_CONSOLE);
        }
    };
    match serde_json::from_str::<Value>(&answer) {
        Ok(answer) if answer["error"].is_string() => problem(answer["error"].as_str().unwrap_or("")),
        Ok(answer) if answer["ask"].is_boolean() => {
            hear(Some(&answer));
            answer
        }
        _ => {
            log::info!("the console gave no answer that this app knows for {what}");
            problem(NO_CONSOLE)
        }
    }
}

fn problem(words: &str) -> Value {
    json!({ "error": words })
}

fn is_problem(answer: &Value) -> bool {
    answer["error"].is_string()
}

async fn let_in(wish: &Value) -> Value {
    if busy() {
        return problem(BUSY);
    }
    let word: String = hbb_common::rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(32)
        .map(char::from)
        .collect();
    let before = {
        let mut door = door();
        let before = door.end(ENDED_HERE);
        door.agree(word.clone(), Instant::now());
        before
    };
    close(before);
    let more = json!({"person": wish["person"], "code": word, "user": wish["user"]});
    let answer = call("let", more).await;
    let listed = !is_problem(&answer) && door().listed(&word, &answer["visitor"]);
    if listed {
        log::info!("a coworker was let in by the person at this computer");
        watch();
        return state();
    }
    // The console said no, so nobody has the word.
    let mut door = door();
    if door.guest.as_ref().map_or(false, |guest| guest.word == word) {
        door.guest = None;
    }
    if is_problem(&answer) {
        answer
    } else {
        problem(NO_CONSOLE)
    }
}

/// Follows one wish of the window. Runs in the process that keeps the connections.
pub async fn follow(wish: &str) -> String {
    let wish: Value = serde_json::from_str(wish).unwrap_or_default();
    door().looked = Some(Instant::now());
    let what = wish["do"].as_str().unwrap_or_default();
    let answer = match what {
        "look" => state(),
        "ask" => {
            let answer = call("ask", json!({"text": wish["text"], "user": wish["user"]})).await;
            if is_problem(&answer) {
                answer
            } else {
                state()
            }
        }
        "close" => {
            let answer = call("close", json!({})).await;
            if is_problem(&answer) {
                answer
            } else {
                state()
            }
        }
        "people" => {
            let answer = call("people", json!({})).await;
            if is_problem(&answer) {
                answer
            } else {
                let mut state = state();
                state["people"] = answer["people"].clone();
                state
            }
        }
        "let" => let_in(&wish).await,
        "end" => {
            // Here first, so that it also works without the console.
            let visits = door().end(ENDED_HERE);
            log::info!("the stay of a coworker was ended at this computer");
            close(visits);
            call("end", json!({})).await;
            state()
        }
        _ => json!({"there": false}),
    };
    answer.to_string()
}

/// The window asks. It runs as the person who is signed in here, so it knows the name.
#[tokio::main(flavor = "current_thread")]
pub async fn from_window(wish: &str) -> String {
    let mut wish: Value = serde_json::from_str(wish).unwrap_or_default();
    if !wish.is_object() {
        return String::new();
    }
    wish["user"] = json!(crate::username());
    let quick = wish["do"] == "look";
    match ask_the_service(wish.to_string(), quick).await {
        Ok(answer) => answer,
        Err(err) => {
            log::debug!("the service was not reached: {err}");
            if quick {
                json!({"there": false}).to_string()
            } else {
                problem("Soni Desktop does not run in the background right now. Please start this computer again.")
                    .to_string()
            }
        }
    }
}

async fn ask_the_service(wish: String, quick: bool) -> hbb_common::ResultType<String> {
    let mut service = crate::ipc::connect(1_000, "").await?;
    service.send(&Data::SoniHelp(wish)).await?;
    let wait = if quick { 2_000 } else { WAIT + 5_000 };
    match service.next_timeout(wait).await? {
        Some(Data::SoniHelp(answer)) => Ok(answer),
        _ => hbb_common::bail!("no answer"),
    }
}

/// Opens the window with the question, from the small menu next to the clock.
pub fn open_window() {
    let link = format!("{}ask-for-help", crate::get_uri_prefix());
    #[cfg(target_os = "macos")]
    std::thread::spawn(move || crate::handle_url_scheme(link));
    #[cfg(target_os = "windows")]
    crate::run_me(vec![link]).ok();
    #[cfg(target_os = "linux")]
    if crate::dbus::invoke_new_connection(link.clone()).is_err() {
        if let Ok(task) = crate::run_me(vec![link]) {
            crate::server::CHILD_PROCESS.lock().unwrap().push(task);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: fn(u64) -> Duration = Duration::from_secs;

    fn agreed(now: Instant) -> Door {
        let mut door = Door::new();
        door.agree("the word".to_owned(), now);
        assert!(door.listed("the word", &json!({"n": 7, "name": "Muhammed"})));
        door
    }

    fn comes(door: &mut Door, visit: i32, now: Instant) -> bool {
        door.opens(|word| word == "the word", visit, now)
    }

    #[test]
    fn soni_help_nobody_comes_in_without_a_word() {
        let now = Instant::now();
        let mut door = Door::new();
        assert!(!door.opens(|_| true, 1, now));
        let mut door = agreed(now);
        assert!(!door.opens(|word| word == "another word", 1, now));
        assert!(comes(&mut door, 1, now));
    }

    #[test]
    fn soni_help_the_word_is_good_for_one_visit() {
        let now = Instant::now();
        let mut door = agreed(now);
        assert!(comes(&mut door, 1, now + S(5)));
        // The same visit opens a second connection, for files.
        assert!(comes(&mut door, 2, now + S(9)));
        door.closed(1, now + S(60));
        assert!(door.pass(now + S(400)).is_empty());
        assert!(door.guest.is_some(), "one connection is still open");
        door.closed(2, now + S(500));
        // It broke off and comes back.
        assert!(comes(&mut door, 3, now + S(560)));
        door.closed(3, now + S(600));
        assert!(door.pass(now + S(719)).is_empty() && door.guest.is_some());
        assert!(!comes(&mut door, 4, now + S(720)), "that was the one visit");
        assert!(door.pass(now + S(720)).is_empty() && door.guest.is_none());
    }

    #[test]
    fn soni_help_a_wrong_connection_ends_nothing() {
        let now = Instant::now();
        let mut door = agreed(now);
        door.closed(99, now + S(5));
        assert!(door.pass(now + S(500)).is_empty() && door.guest.is_some());
        assert!(comes(&mut door, 1, now + S(501)));
    }

    #[test]
    fn soni_help_an_end_stays_an_end() {
        for why in [HOUR_OVER, ENDED_HERE, ENDED_THERE] {
            for relay in [false, true] {
                assert!(
                    !crate::client::check_if_retry("error", "Connection Error", why, relay),
                    "{why}"
                );
            }
        }
    }

    #[test]
    fn soni_help_the_hour_ends_the_visit() {
        let now = Instant::now();
        let mut door = agreed(now);
        assert!(comes(&mut door, 5, now + S(3000)));
        assert!(door.pass(now + S(3599)).is_empty());
        assert_eq!(door.pass(now + S(3600)), vec![5]);
        assert_eq!(door.words, vec![(5, HOUR_OVER)]);
        assert!(!comes(&mut door, 6, now + S(3601)));
        door.closed(5, now + S(3602));
        assert!(door.words.is_empty());
        // Nobody came: the word is gone after an hour as well.
        let mut door = agreed(now);
        assert!(!comes(&mut door, 6, now + S(3600)));
    }

    #[test]
    fn soni_help_the_console_has_the_last_word() {
        let now = Instant::now();
        let mut door = agreed(now);
        let known = |left: i64| json!({"ask": true, "let": true, "request": null,
            "visitor": {"n": 7, "name": "Muhammed", "left": left, "here": false}});
        let nobody = json!({"ask": true, "let": true, "request": null, "visitor": null});
        assert!(comes(&mut door, 1, now));
        // It can make the time shorter, never longer.
        door.hear(Some(&known(999_999)), now + S(10));
        assert_eq!(door.pass(now + S(3600)), vec![1]);
        let mut door = agreed(now);
        assert!(comes(&mut door, 1, now));
        door.hear(Some(&known(30)), now + S(10));
        assert!(door.pass(now + S(39)).is_empty());
        assert_eq!(door.pass(now + S(40)), vec![1]);
        // It does not know the coworker any more: somebody ended it there.
        let mut door = agreed(now);
        assert!(comes(&mut door, 1, now));
        assert!(door.hear(Some(&nobody), now + S(19)).is_empty(), "it was let in just now");
        assert_eq!(door.hear(Some(&nobody), now + S(20)), vec![1]);
        assert_eq!(door.words, vec![(1, ENDED_THERE)]);
        // An older console says nothing about it. The hour still counts.
        let mut door = agreed(now);
        assert!(comes(&mut door, 1, now));
        assert!(door.hear(None, now + S(100)).is_empty() && door.guest.is_some());
        assert_eq!(door.state(false, now)["there"], false);
    }

    #[test]
    fn soni_help_the_console_hears_who_is_in() {
        let now = Instant::now();
        assert_eq!(Door::new().told(), json!({"n": 0, "in": []}));
        let mut door = agreed(now);
        assert_eq!(door.told(), json!({"n": 7, "in": []}));
        comes(&mut door, 3, now);
        comes(&mut door, 3, now);
        comes(&mut door, 4, now);
        assert_eq!(door.told(), json!({"n": 7, "in": [3, 4]}));
        assert!(!door.told().to_string().contains("the word"));
    }

    #[test]
    fn soni_help_the_window_sees_the_state_but_not_the_word() {
        let now = Instant::now();
        let mut door = Door::new();
        assert_eq!(door.state(false, now), json!({"there": false}));
        let said = json!({"ask": true, "let": false, "visitor": null, "request":
            {"n": 3, "text": "The printer", "state": "open", "ago": 20, "by": null, "took": null, "how": null}});
        door.hear(Some(&said), now);
        let seen = door.state(true, now + S(4));
        assert_eq!(seen["request"]["ago"], 24);
        assert_eq!(seen["request"]["took"], Value::Null);
        assert_eq!((&seen["ask"], &seen["let"], &seen["busy"]), (&json!(true), &json!(false), &json!(true)));
        assert_eq!(seen["guest"], Value::Null);
        door.agree("the word".to_owned(), now);
        assert_eq!(door.state(false, now)["guest"], Value::Null, "the console has not answered yet");
        door.listed("the word", &json!({"n": 7, "name": "Muhammed"}));
        let seen = door.state(false, now + S(600));
        assert_eq!(seen["guest"], json!({"name": "Muhammed", "left": 3000, "here": false, "came": false}));
        assert!(!seen.to_string().contains("the word"));
    }

    #[test]
    fn soni_help_a_later_answer_does_not_belong_to_another_word() {
        let now = Instant::now();
        let mut door = Door::new();
        door.agree("first".to_owned(), now);
        door.agree("second".to_owned(), now);
        assert!(!door.listed("first", &json!({"n": 7, "name": "Muhammed"})));
        assert!(!door.listed("second", &Value::Null), "the console has nobody on its list");
        assert!(door.listed("second", &json!({"n": 8, "name": "Carlos"})));
    }

    #[test]
    fn soni_help_asks_more_often_while_somebody_waits() {
        let now = Instant::now();
        let mut door = Door::new();
        assert!(!door.hurry(now));
        let said = |state: &str, ago: i64| json!({"ask": true, "let": true, "visitor": null,
            "request": {"state": state, "ago": ago}});
        door.hear(Some(&said("open", 5)), now);
        assert!(!door.hurry(now), "nobody looks at the window");
        door.looked = Some(now);
        assert!(door.hurry(now + S(9)));
        assert!(!door.hurry(now + S(10)));
        door.hear(Some(&said("done", 5)), now);
        assert!(!door.hurry(now));
        door.hear(Some(&said("taken", PATIENCE)), now);
        assert!(!door.hurry(now));
        door.agree("the word".to_owned(), now);
        assert!(door.hurry(now));
        assert!(comes(&mut door, 1, now));
        assert!(!door.hurry(now), "an open visit is told every few seconds anyway");
    }
}
