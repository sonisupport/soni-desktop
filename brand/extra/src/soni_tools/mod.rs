//! Other remote access tools on this computer, such as AnyDesk.
//!
//! Nothing happens without a word from the console. With it, this computer looks once a day for
//! such tools and tells the administrators what it has found. What they turn off is closed, does
//! not start by itself any more, and is closed again when somebody opens it. They can take that
//! back at any time: nothing is deleted, and each change is written down before it is made.
//!
//! Only tools from a list can be turned off: the list in this app, and the few that the
//! administrators add to it within narrow limits (see list.rs). Without the console this computer
//! only watches. Only Windows has all this.
//!
//! - list.rs, list.txt, everyday.txt: the tools, and how to recognize them
//! - look.rs: looks for them everywhere on this computer
//! - read.rs: reads command lines, shortcuts, tasks and a part of Windows' log
//! - finds.rs: makes one line of everything that belongs to the same tool
//! - hints.rs, check.rs: other programs that are worth a look
//! - off.rs: turns a tool off, and puts everything back
//! - work.rs: does all this in the background, and talks with the console

mod finds;
mod hints;
mod list;
mod read;

#[cfg(windows)]
mod check;
#[cfg(windows)]
mod look;
#[cfg(windows)]
mod off;
#[cfg(windows)]
mod work;

#[cfg(windows)]
pub use work::{give_back, hear, hurry, tell};

use list::Added;
use serde_derive::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashSet},
    time::Duration,
};

const DAY: i64 = 24 * 60 * 60;
/// So many events wait while the console cannot be reached.
const MOST_EVENTS: usize = 40;
/// So many programs that are worth a look are told in one day.
const MOST_HINTS: usize = 50;
const MOST_ADDED: usize = 50;
/// After an emergency the connection has to hold so long before anything is closed again.
const STEADY: Duration = Duration::from_secs(10 * 60);

/// What the console wants from this computer.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Wanted {
    /// Counts up with each ordered search.
    scan: u64,
    /// The tools that must not run here.
    off: Vec<String>,
    /// After so many minutes without the console, nothing is closed here any more. 0 is never.
    away: u64,
    /// The tools that the administrators have added to the list.
    more: Vec<Added>,
    /// True when they also want to hear about other programs that are worth a look.
    hints: bool,
}

impl Wanted {
    /// None when it makes no sense. Then everything stays as it is.
    fn read(word: &Value, known: impl Fn(&str) -> bool) -> Option<Self> {
        // Without this list it is a slip, and a slip must not turn anything on again.
        word.get("off").filter(|off| off.is_array())?;
        let mut wanted: Self = serde_json::from_value(word.clone()).ok()?;
        let mut ids = HashSet::new();
        wanted.more.retain(|one| one.is_fine() && ids.insert(one.id.clone()));
        wanted.more.truncate(MOST_ADDED);
        let is_added = |tool: &str| wanted.more.iter().any(|one| one.id == tool);
        wanted.off.retain(|tool| known(tool) || is_added(tool));
        wanted.off.sort();
        wanted.off.dedup();
        Some(wanted)
    }

    fn is_off(&self, tool: &str) -> bool {
        self.off.iter().any(|off| off == tool)
    }
}

/// True when it is time for the next search. The last one has a time and a number. A time in the
/// future means that the clock was wrong.
fn is_due(now: i64, last: Option<(i64, u64)>, ordered: u64) -> bool {
    last.map_or(true, |(at, number)| ordered > number || at > now || now - at >= DAY)
}

/// Whether every tool may run because of an emergency. `silent` is the time since the console's
/// last word, and `steady` the time for which it has been talking again.
fn is_emergency(before: bool, away: u64, silent: Duration, steady: Duration) -> bool {
    if away == 0 {
        return false;
    }
    let silent = silent >= Duration::from_secs(away.saturating_mul(60));
    silent || (before && steady < STEADY)
}

/// Something that the administrators should know.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Event {
    /// Its time in milliseconds, and its number at the same time.
    n: i64,
    /// About a tool: `seen`: somebody has opened it. `closed`: the same, and it was closed.
    /// `again`: it was about to start by itself again. `let`: it may run, because the console is
    /// out of reach. About another program: see `Hint`.
    what: String,
    /// Empty for a program that is in no list.
    tool: String,
    name: String,
    user: String,
    place: String,
    port: u16,
}

impl Event {
    fn is_hint(&self) -> bool {
        self.tool.is_empty()
    }
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
struct Events(Vec<Event>);

impl Events {
    /// When there are too many, hints are dropped first, and then whatever is the oldest.
    fn add(&mut self, now: i64, event: Event) {
        let last = self.0.last().map_or(0, |event| event.n);
        let n = now.max(last + 1);
        self.0.push(Event { n, ..event });
        while self.0.len() > MOST_EVENTS {
            let first = self.0.iter().position(Event::is_hint).unwrap_or(0);
            self.0.remove(first);
        }
    }

    /// The console has everything up to this one. True when that is news.
    fn arrived(&mut self, n: i64) -> bool {
        let before = self.0.len();
        self.0.retain(|event| event.n > n);
        before != self.0.len()
    }

    /// The age goes along, because the clock of a computer can be wrong.
    fn tell(&self, now: i64) -> Option<Value> {
        let tell = |event: &Event| {
            let mut one = json!(event);
            one["ago"] = json!((now - event.n).max(0) / 1000);
            one
        };
        (!self.0.is_empty()).then(|| self.0.iter().map(tell).collect())
    }
}

/// The hints of the last day, and when each of them was told.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
struct Hints(BTreeMap<String, i64>);

impl Hints {
    /// True once a day for the same thing. `now` is in seconds.
    fn is_news(&mut self, key: String, now: i64) -> bool {
        // A time in the future means that the clock was wrong.
        self.0.retain(|_, at| *at <= now && now - *at < DAY);
        if self.0.len() >= MOST_HINTS || self.0.contains_key(&key) {
            return false;
        }
        self.0.insert(key, now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soni_tools_read_what_the_console_wants() {
        let known = |tool: &str| tool == "anydesk" || tool == "teamviewer";
        let word = json!({"have": "x", "got": 3, "scan": 7, "away": 10,
            "off": ["teamviewer", "explorer", "anydesk", "anydesk"]});
        let wanted = Wanted::read(&word, known).unwrap();
        assert_eq!((wanted.scan, wanted.away), (7, 10));
        assert_eq!(wanted.off, ["anydesk", "teamviewer"]);
        assert!(wanted.is_off("anydesk") && !wanted.is_off("explorer"));
        assert!(!wanted.hints && wanted.more.is_empty());
        assert_eq!(Wanted::read(&json!({"off": []}), known), Some(Wanted::default()));
        // What makes no sense must not turn anything on or off.
        for odd in [
            json!(null),
            json!(3),
            json!({}),
            json!([]),
            json!({"scan": 1}),
            json!({"off": null}),
            json!({"off": {}}),
            json!({"off": "anydesk"}),
            json!({"off": [1]}),
            json!({"off": [], "scan": -1}),
            json!({"off": [], "more": {"id": "own-1"}}),
            json!({"off": [], "more": [{"id": "own-1", "name": "Fast Support", "files": "fast*.exe"}]}),
            json!({"off": [], "hints": 1}),
        ] {
            assert_eq!(Wanted::read(&odd, known), None, "{odd}");
        }
    }

    #[test]
    fn soni_tools_read_what_the_administrators_have_added() {
        let one = |id: &str, file: &str| json!({"id": id, "name": "Fast Support", "files": [file]});
        let word = json!({"hints": true, "off": ["own-1", "own-2", "own-3", "anydesk"],
            "more": [one("own-1", "fastsupport*.exe"), one("own-2", "explorer.exe"), one("own-1", "another*.exe")]});
        let wanted = Wanted::read(&word, |_| false).unwrap();
        assert!(wanted.hints);
        // The second one would hit a part of Windows, and the third one has a number that is taken.
        assert_eq!(wanted.more.len(), 1);
        assert_eq!(wanted.more[0].files, ["fastsupport*.exe"]);
        assert_eq!(wanted.off, ["own-1"]);
        let many: Vec<Value> = (0..80).map(|n| one(&format!("own-{n}"), "fastsupport*.exe")).collect();
        let wanted = Wanted::read(&json!({"more": many, "off": ["own-0", "own-79"]}), |_| false).unwrap();
        assert_eq!(wanted.more.len(), MOST_ADDED);
        assert_eq!(wanted.off, ["own-0"]);
    }

    #[test]
    fn soni_tools_search_once_a_day() {
        assert!(is_due(1000, None, 0));
        assert!(!is_due(1000 + DAY - 1, Some((1000, 4)), 4));
        assert!(is_due(1000 + DAY, Some((1000, 4)), 4));
        assert!(is_due(1001, Some((1000, 4)), 5));
        assert!(!is_due(1001, Some((1000, 4)), 3));
        assert!(is_due(999, Some((1000, 4)), 4));
    }

    #[test]
    fn soni_tools_only_watch_in_an_emergency() {
        let minutes = |n: u64| Duration::from_secs(n * 60);
        // Nobody has allowed it.
        assert!(!is_emergency(false, 0, minutes(500), minutes(0)));
        assert!(!is_emergency(true, 0, minutes(500), minutes(0)));
        assert!(!is_emergency(false, 10, minutes(9), minutes(0)));
        assert!(is_emergency(false, 10, minutes(10), minutes(0)));
        // The console is back, but not for long.
        assert!(is_emergency(true, 10, minutes(0), minutes(9)));
        assert!(!is_emergency(true, 10, minutes(0), minutes(10)));
        assert!(!is_emergency(false, 10, minutes(0), minutes(1)));
        assert!(is_emergency(false, u64::MAX, minutes(1), minutes(0)) == false);
    }

    #[test]
    fn soni_tools_keep_events_until_the_console_has_them() {
        let event = |what: &str, tool: &str| Event {
            what: what.to_owned(),
            tool: tool.to_owned(),
            name: "AnyDesk".to_owned(),
            user: "somebody".to_owned(),
            place: r"C:\AnyDesk.exe".to_owned(),
            ..Default::default()
        };
        let mut events = Events::default();
        assert_eq!(events.tell(5), None);
        events.add(1_000, event("closed", "anydesk"));
        events.add(1_000, event("closed", "anydesk"));
        let told = events.tell(61_500).unwrap();
        assert_eq!(told[0], json!({"n": 1_000, "what": "closed", "tool": "anydesk",
            "name": "AnyDesk", "user": "somebody", "place": r"C:\AnyDesk.exe", "port": 0, "ago": 60}));
        assert_eq!(told[1]["n"], 1_001);
        // The clock went back.
        assert_eq!(events.tell(0).unwrap()[0]["ago"], 0);
        assert!(!events.arrived(999));
        assert!(events.arrived(1_000));
        assert_eq!(events.0.len(), 1);
        // Hints make room for everything else.
        events.add(2_000, event("talks", ""));
        for n in 0..MOST_EVENTS as i64 - 1 {
            events.add(n, event("closed", "anydesk"));
        }
        assert_eq!(events.0.len(), MOST_EVENTS);
        assert!(!events.0.iter().any(Event::is_hint));
        events.add(0, event("again", "anydesk"));
        events.add(0, event("unsigned", ""));
        assert_eq!(events.0.len(), MOST_EVENTS);
        assert_eq!(events.0.last().map(|event| event.what.as_str()), Some("again"));
        assert!(events.0.windows(2).all(|two| two[0].n < two[1].n));
        assert!(events.arrived(i64::MAX) && events.0.is_empty());
    }

    #[test]
    fn soni_tools_tell_the_same_hint_once_a_day() {
        let mut hints = Hints::default();
        let mut is_news = |key: &str, now: i64| hints.is_news(key.to_owned(), now);
        assert!(is_news("a", 1_000) && is_news("b", 1_000));
        assert!(!is_news("a", 1_000) && !is_news("a", 1_000 + DAY - 1));
        assert!(is_news("a", 1_000 + DAY));
        // The clock was wrong, and is right again.
        assert!(is_news("a", 500));
        // Too many on one day.
        let many = (0..90).filter(|n| is_news(&n.to_string(), 600)).count();
        assert_eq!(many, MOST_HINTS - 1);
        assert!(!is_news("new", 700));
        assert!(is_news("new", 600 + DAY));
    }
}
