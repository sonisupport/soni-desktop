//! The work in the background, and the talk with the console.

use super::{
    check::Checker,
    finds::{self, Trace, What},
    is_due, is_emergency, list,
    look::{self, Eyes, Look, Program, Way},
    off::{self, Step},
    Event, Events, Hints, Wanted,
};
use hbb_common::{get_time, log, ResultType};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::{Condvar, Mutex, MutexGuard, Once, OnceLock},
    thread::JoinHandle,
    time::{Duration, Instant},
};

/// So often the running programs are compared with what must not run.
const ROUND: Duration = Duration::from_secs(10);
/// So often everything that starts with Windows is compared, even when nothing happens.
const COMPARE: Duration = Duration::from_secs(60 * 60);
/// And so soon again after a tool was opened.
const COMPARE_OPENED: Duration = Duration::from_secs(60);
/// What did not work is tried again after so long.
const AGAIN: Duration = Duration::from_secs(10 * 60);
/// Somebody who opens a tool over and over is one event, not many.
const SAME: Duration = Duration::from_secs(5 * 60);
/// Right after something new, the next check-ins come quickly.
const NEWS: Duration = Duration::from_secs(30);
/// Check-ins are 15 seconds apart. A longer pause than this is a gap in the connection.
const GAP: Duration = Duration::from_secs(90);
/// When the console does not say a word about these tools for so long, this is over, and everything
/// goes back as it was. A single answer without it can be a mistake.
const OVER: Duration = Duration::from_secs(10 * 60);
/// After the start and after a change of the list, all that runs is new. So long it does not count
/// as opened by somebody.
const QUIET: Duration = Duration::from_secs(3 * 60);
/// More traces than this are not kept.
const MOST_TRACES: usize = 300;
/// And no longer places than this.
const MOST_LETTERS: usize = 500;
/// So many changes are written down for one tool. What has no room there is not changed.
const MOST_STEPS: usize = 50;
/// So long a tool may need to take itself off this computer.
const REMOVES: Duration = Duration::from_secs(10 * 60);

struct Desk {
    /// None while the console does not want anything.
    wanted: Option<Wanted>,
    report: Option<Value>,
    /// The sum of the report that the console has.
    have: String,
    events: Events,
    searching: bool,
    /// Since when there is something new.
    news: Option<Instant>,
    /// The last word from the console. Before that, the start of this program.
    heard: Option<Instant>,
    /// Since when the console has been talking without a gap.
    steady: Option<Instant>,
    /// And since when it has not said anything about these tools.
    nothing: Option<Instant>,
}

static DESK: Mutex<Desk> = Mutex::new(Desk {
    wanted: None,
    report: None,
    have: String::new(),
    events: Events(Vec::new()),
    searching: false,
    news: None,
    heard: None,
    steady: None,
    nothing: None,
});
static WAKE: Condvar = Condvar::new();

fn desk() -> MutexGuard<'static, Desk> {
    DESK.lock().unwrap_or_else(|broken| broken.into_inner())
}

impl Desk {
    /// The sum of a report that the console does not have.
    fn waits(&self) -> bool {
        let sum = self.report.as_ref().and_then(|report| report["sum"].as_str());
        sum.map_or(false, |sum| sum != self.have)
    }
}

/// Only the installed app does this, and only its part that runs with the rights of Windows.
fn is_ours() -> bool {
    static OURS: OnceLock<bool> = OnceLock::new();
    *OURS.get_or_init(|| crate::platform::is_installed() && crate::platform::is_root())
}

/// What the console said, or nothing when it does not want to know about these tools.
pub fn hear(word: Option<&Value>) {
    if !is_ours() {
        return;
    }
    begin();
    let mut desk = desk();
    let now = Instant::now();
    let is_gap = desk.heard.map_or(true, |at| at.elapsed() > GAP);
    if desk.steady.is_none() || is_gap {
        desk.steady = Some(now);
    }
    if word.is_some() {
        desk.nothing = None;
    } else if desk.nothing.is_none() || is_gap {
        desk.nothing = Some(now);
    }
    desk.heard = Some(now);
    let wanted = match word {
        None => None,
        Some(word) => {
            desk.have = word["have"].as_str().unwrap_or_default().to_owned();
            if desk.events.arrived(word["got"].as_i64().unwrap_or_default()) {
                keep("Events", &desk.events);
            }
            let Some(wanted) = Wanted::read(word, can_be_off) else {
                log::warn!("The console wants something strange about remote access tools: {word}");
                return;
            };
            Some(wanted)
        }
    };
    if desk.wanted != wanted {
        // Good for the next start, too, until the console says something else.
        keep("Wanted", &wanted);
        desk.wanted = wanted;
        WAKE.notify_all();
    }
}

fn can_be_off(tool: &str) -> bool {
    let of_windows = [look::REMOTE_DESKTOP, look::REMOTE_ASSISTANCE, look::QUICK_ASSIST];
    of_windows.contains(&tool) || list::is_tool(tool)
}

/// The word for the console. The report goes along while the console has another one, and events
/// until they have arrived.
pub fn tell() -> Option<Value> {
    if !is_ours() {
        return None;
    }
    begin();
    let desk = desk();
    desk.wanted.as_ref()?;
    let now = get_time();
    let mut word = json!({
        "now": now / 1000,
        "searching": desk.searching,
    });
    if let Some(report) = &desk.report {
        word["sum"] = report["sum"].clone();
        if desk.waits() {
            word["report"] = report.clone();
        }
    }
    if let Some(events) = desk.events.tell(now) {
        word["events"] = events;
    }
    Some(word)
}

/// True for a moment after something new that the console does not have yet.
pub fn hurry() -> bool {
    let desk = desk();
    desk.wanted.is_some()
        && desk.news.map_or(false, |at| at.elapsed() < NEWS)
        && (desk.waits() || !desk.events.0.is_empty())
}

/// Starts the work, once.
fn begin() {
    static BEGUN: Once = Once::new();
    BEGUN.call_once(|| {
        let mut desk = desk();
        desk.heard = Some(Instant::now());
        // What was wanted before the last restart counts until the console says something else.
        desk.wanted = load("Wanted").flatten();
        desk.events = load("Events").unwrap_or_default();
        let before = desk.wanted.clone().unwrap_or_default();
        let worker = std::thread::Builder::new().name("soni_tools".to_owned());
        if let Err(err) = worker.spawn(move || work(before)) {
            log::error!("Nothing looks for remote access tools: {err}");
        }
    });
}

/// Only Windows itself and administrators can write there.
fn place_of_notes() -> String {
    format!(r"SOFTWARE\{}\Tools", crate::get_app_name())
}

fn load<T: DeserializeOwned>(name: &str) -> Option<T> {
    let notes = look::machine().open_subkey(place_of_notes()).ok()?;
    let note: String = notes.get_value(name).ok()?;
    let read = serde_json::from_str(&note);
    if let Err(err) = &read {
        log::warn!("The note {name} about remote access tools cannot be read: {err}");
        // It can be the only place where it says how everything was.
        keep(&format!("{name} unread"), &note);
    }
    read.ok()
}

/// True when it was written.
fn keep(name: &str, what: &impl Serialize) -> bool {
    let write = || -> ResultType<()> {
        let (notes, _) = look::machine().create_subkey(place_of_notes())?;
        Ok(notes.set_value(name, &serde_json::to_string(what)?)?)
    };
    let written = write();
    if let Err(err) = &written {
        log::error!("The note {name} about remote access tools was not written: {err}");
    }
    written.is_ok()
}

/// What the last whole search has found.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Last {
    at: i64,
    /// The number with which it was ordered.
    scan: u64,
    whole: bool,
    traces: Vec<Trace>,
    visits: BTreeMap<String, i64>,
}

struct Worker {
    eyes: Eyes,
    last: Option<Last>,
    /// The search that is under way, and its number.
    search: Option<(u64, JoinHandle<Look>)>,
    /// When a search did not work.
    no_search: Option<Instant>,
    /// What is turned off here, with everything that was changed for it.
    off: BTreeMap<String, Vec<Step>>,
    /// What had to be off in the last round.
    wished: Vec<String>,
    /// What has to be off again while some of it was still on its way back.
    renewed: BTreeSet<String>,
    /// The tools for which something did not work, and when.
    stuck: HashMap<String, Instant>,
    /// When everything that starts with Windows was compared.
    compared: Option<Instant>,
    /// True when something that must not run was opened after that.
    opened: bool,
    emergency: bool,
    /// The tools that somebody has opened in an emergency.
    let_run: BTreeSet<String>,
    /// Those whose services were started again for it, since this program runs.
    started: BTreeSet<String>,
    /// The programs that take a tool off this computer right now, and since when.
    removers: HashMap<u32, Instant>,
    /// The last event about each tool.
    told: HashMap<String, Instant>,
    /// The tools that ran in the last round, with the numbers of their programs.
    ran: HashSet<(String, u32)>,
    /// Since when it is known what runs here.
    quiet: Instant,
    /// Looks at signatures while the console wants to hear about them.
    checker: Option<Checker>,
    hints: Hints,
}

fn is_old(at: Option<&Instant>, age: Duration) -> bool {
    at.map_or(true, |at| at.elapsed() >= age)
}

/// `before` is what was wanted before the restart, so that is nothing new.
fn work(before: Wanted) {
    let mut worker = Worker {
        eyes: Eyes::new(before.more),
        last: load("Last"),
        search: None,
        no_search: None,
        off: load("Off").unwrap_or_default(),
        wished: before.off,
        renewed: BTreeSet::new(),
        stuck: HashMap::new(),
        compared: None,
        opened: false,
        // Whoever signs in restarts this program. That must not end an emergency.
        emergency: load("Emergency").unwrap_or_default(),
        let_run: load("LetRun").unwrap_or_default(),
        started: BTreeSet::new(),
        removers: HashMap::new(),
        told: HashMap::new(),
        ran: HashSet::new(),
        quiet: Instant::now(),
        checker: None,
        hints: load("Hints").unwrap_or_default(),
    };
    loop {
        let (wanted, silent, steady, nothing) = {
            let desk = desk();
            let since = |at: Option<Instant>| at.map_or(Duration::ZERO, |at| at.elapsed());
            let wanted = desk.wanted.clone();
            (wanted, since(desk.heard), since(desk.steady), since(desk.nothing))
        };
        match wanted {
            Some(wanted) => worker.round(&wanted, silent, steady),
            None => worker.rest(nothing >= OVER && silent <= GAP),
        }
        let start = Instant::now();
        let waited = WAKE.wait_timeout(desk(), ROUND);
        let (mut desk, _) = waited.unwrap_or_else(|broken| broken.into_inner());
        if start.elapsed() > ROUND * 3 {
            // The computer was asleep. That does not count as silence of the console.
            desk.heard = Some(Instant::now());
            desk.steady = None;
            desk.nothing = None;
        }
    }
}

impl Worker {
    fn round(&mut self, wanted: &Wanted, silent: Duration, steady: Duration) {
        let is_learned = self.eyes.learn(&wanted.more);
        if is_learned {
            self.quiet = Instant::now();
            // Something that is off may be none of these tools any more.
            self.compared = None;
        }
        let emergency = is_emergency(self.emergency, wanted.away, silent, steady);
        if emergency != self.emergency {
            self.emergency = emergency;
            keep("Emergency", &emergency);
            log::info!("No contact to the console, so nothing is closed here: {emergency}");
        }
        self.put_back(wanted);
        let programs = self.eyes.programs();
        if emergency {
            self.let_run(wanted, &programs);
        } else {
            self.keep_off(wanted, &programs, is_learned);
        }
        self.search(wanted);
        let programs = self.eyes.programs();
        self.watch(wanted, &programs);
        self.hint(wanted);
        self.remember(&programs);
        self.report(wanted, &programs);
    }

    /// The console does not want anything here. When this is over, everything goes back as it was.
    fn rest(&mut self, is_over: bool) {
        self.checker = None;
        if is_over {
            self.put_back(&Wanted::default());
        }
    }

    /// True when something did not work only a moment ago.
    fn waits(&self, tool: &str) -> bool {
        !is_old(self.stuck.get(tool), AGAIN) && self.stuck.contains_key(tool)
    }

    /// Everything that was turned off and may run again.
    fn put_back(&mut self, wanted: &Wanted) {
        // A new wish has its turn right away, whatever did not work before.
        let wished = std::mem::replace(&mut self.wished, wanted.off.clone());
        self.stuck.retain(|tool, _| wished.contains(tool) == wanted.is_off(tool));
        self.renewed.retain(|tool| wanted.is_off(tool));
        let is_half = |tool: &&String| !wished.contains(tool) && self.off.contains_key(*tool);
        let half: Vec<String> = wanted.off.iter().filter(is_half).cloned().collect();
        if !half.is_empty() {
            self.renewed.extend(half);
            self.compared = None;
        }
        let over = |tool: &&String| !wanted.is_off(tool) && !self.waits(tool);
        let over: Vec<String> = self.off.keys().filter(over).cloned().collect();
        for tool in over {
            self.stuck.remove(&tool);
            let left = undo(&tool, self.off.remove(&tool).unwrap_or_default());
            if !left.is_empty() {
                self.off.insert(tool.clone(), left);
                self.stuck.insert(tool, Instant::now());
            }
            keep("Off", &self.off);
        }
    }

    /// Nothing is closed in an emergency. A tool that somebody opens gets its services back, because
    /// without them some do not work.
    fn let_run(&mut self, wanted: &Wanted, programs: &[Program]) {
        for program in programs.iter().filter(|program| wanted.is_off(&program.trace.tool)) {
            let tool = &program.trace.tool;
            // Windows can start again in the middle of an emergency. Then they stand still again.
            if self.started.insert(tool.clone()) {
                off::let_run(self.off.get(tool).map_or(&[][..], Vec::as_slice));
            }
            if self.let_run.insert(tool.clone()) {
                keep("LetRun", &self.let_run);
                self.event(event_about("let", &program.trace));
            }
        }
    }

    /// Closes what must not run here, and everything through which it starts by itself. What is found
    /// only because of a new description (`is_learned`) has not switched itself on again.
    fn keep_off(&mut self, wanted: &Wanted, programs: &[Program], is_learned: bool) {
        let runs = |tool: &str| programs.iter().any(|program| program.trace.tool == tool);
        // What ran because of an emergency.
        let over = std::mem::take(&mut self.let_run);
        self.started.clear();
        if !over.is_empty() {
            keep("LetRun", &self.let_run);
        }
        // To read everything that starts with Windows takes a moment, so not in every round.
        let has_to = |tool: &String| {
            !self.waits(tool) && (!self.off.contains_key(tool) || self.stuck.contains_key(tool))
        };
        let opened = self.opened || wanted.off.iter().any(|tool| runs(tool));
        let compare = !over.is_empty()
            || wanted.off.iter().any(has_to)
            || (opened && is_old(self.compared.as_ref(), COMPARE_OPENED))
            || is_old(self.compared.as_ref(), COMPARE);
        // Whoever opens a tool may switch it on for the next start of Windows, too.
        self.opened = opened && !compare;
        let mut ways = (compare && !wanted.off.is_empty()).then(|| {
            self.compared = Some(Instant::now());
            self.eyes.ways()
        });
        if ways.as_ref().map_or(false, |ways| self.let_go(ways)) {
            // It can be another tool that must not run here either.
            ways = Some(self.eyes.ways());
        }
        for tool in &wanted.off {
            let is_first = self.renewed.remove(tool) || !self.off.contains_key(tool);
            let is_second_try = self.stuck.contains_key(tool);
            let worked = self.turn_off(tool, ways.as_deref());
            if !self.off.contains_key(tool) {
                // It could not be written down. The next try comes later.
                continue;
            }
            let closed = if worked || runs(tool) { self.close(tool) } else { None };
            let name = self.name_of(tool, wanted, programs);
            if is_first {
                log::info!("{name} is turned off on this computer");
                continue;
            }
            let is_again = worked && !is_second_try && !is_learned;
            if closed.is_none() && !is_again {
                continue;
            }
            if over.contains(tool) {
                if closed.is_some() {
                    say(&format!("Soni Desktop works again, so {name} is closed now."));
                }
                continue;
            }
            let is_opened = closed.is_some() && self.is_news(tool);
            if is_opened {
                say(&format!(
                    "{name} is switched off on this computer. Please use Soni Desktop.\n\n\
                     Questions? Please ask an administrator."
                ));
            }
            // These are two different things, so one of them does not hide the other.
            let is_again = is_again && self.is_news(&format!("again {tool}"));
            if is_opened || is_again {
                self.event(Event {
                    what: if is_again { "again" } else { "closed" }.to_owned(),
                    tool: tool.clone(),
                    name,
                    place: closed.map_or_else(String::new, |trace| trace.place),
                    ..Default::default()
                });
            }
        }
    }

    /// A tool can be described wrong at first, in the console or in the list. What was switched off
    /// because of that gets back what it had. What is not in Windows' lists right now stays as it is:
    /// somebody may not be signed in. True when there was something like that.
    fn let_go(&mut self, ways: &[Way]) -> bool {
        let mut is_changed = false;
        for (tool, steps) in &mut self.off {
            let is_other = |step: &Step| {
                let way = ways.iter().find(|way| step.is_of(&way.trace.what));
                way.map_or(false, |way| way.trace.tool != *tool && way.is_settled())
            };
            let all = std::mem::take(steps).into_iter();
            let (other, rest): (Vec<Step>, Vec<Step>) = all.partition(is_other);
            *steps = rest;
            if !other.is_empty() {
                log::info!("Something on this computer is not {tool} after all");
                steps.extend(undo(tool, other));
                is_changed = true;
            }
        }
        if is_changed {
            keep("Off", &self.off);
        }
        is_changed
    }

    /// Tells when somebody opens a tool that may run here.
    fn watch(&mut self, wanted: &Wanted, programs: &[Program]) {
        let one = |program: &Program| (program.trace.tool.clone(), program.pid);
        let before = std::mem::replace(&mut self.ran, programs.iter().map(one).collect());
        if !is_old(Some(&self.quiet), QUIET) {
            return;
        }
        for program in programs {
            let tool = &program.trace.tool;
            let ran = before.iter().any(|(before, _)| before == tool);
            // Some tools start further programs by themselves. That is nothing new.
            let is_opened = !before.contains(&one(program)) && (program.by_hand || !ran);
            if is_opened
                && tool != list::OTHER
                && !wanted.is_off(tool)
                && self.is_news(&format!("seen {tool}"))
            {
                self.event(event_about("seen", &program.trace));
            }
        }
    }

    /// Tells about other programs that are worth a look, when the console wants to hear that.
    fn hint(&mut self, wanted: &Wanted) {
        let loose = self.eyes.loose();
        if !wanted.hints {
            self.checker = None;
            return;
        }
        if self.checker.is_none() {
            self.checker = Checker::new();
        }
        let mut hints = self.eyes.on_usual_ports();
        if let Some(checker) = &self.checker {
            loose.into_iter().for_each(|path| checker.ask(path));
            hints.extend(checker.told());
        }
        for hint in hints {
            if self.hints.is_news(hint.key(), get_time() / 1000) {
                keep("Hints", &self.hints);
                self.event(Event {
                    what: hint.what.to_owned(),
                    name: hint.name,
                    place: hint.place,
                    port: hint.port,
                    ..Default::default()
                });
            }
        }
    }

    /// False when the last time was only a moment ago.
    fn is_news(&mut self, tool: &str) -> bool {
        let before = self.told.insert(tool.to_owned(), Instant::now());
        is_old(before.as_ref(), SAME)
    }

    /// Switches off whatever is still on. True when there was something, and it worked. `ways` is
    /// everything that starts with Windows, when it was read in this round.
    fn turn_off(&mut self, tool: &str, ways: Option<&[Way]>) -> bool {
        if self.waits(tool) {
            return false;
        }
        let is_first = !self.off.contains_key(tool);
        let mut known = self.off.get(tool).cloned().unwrap_or_default();
        let is_known = |step: &Step| known.iter().any(|one| one.is_about(step));
        let all = Step::open(tool, ways.unwrap_or_default()).into_iter();
        let (mut open, mut new): (Vec<Step>, Vec<Step>) = all.partition(is_known);
        if known.len() + new.len() > MOST_STEPS {
            // Some tools come with a new name each time, and leave the old ones behind.
            known.retain(|step| !step.is_gone());
            let room = MOST_STEPS.saturating_sub(known.len());
            if new.len() > room {
                log::warn!("{} parts of {tool} stay as they are", new.len() - room);
            }
            // Nobody could put back what is not written down.
            new.truncate(room);
        }
        open.extend(new.iter().cloned());
        // Also without any step. Then this tool is known to be off.
        if is_first || !new.is_empty() {
            known.extend(new);
            self.off.insert(tool.to_owned(), known);
            if !keep("Off", &self.off) {
                // Without the note, nobody could ever put this back.
                self.off = load("Off").unwrap_or_default();
                self.stuck.insert(tool.to_owned(), Instant::now());
                return false;
            }
        }
        let mut worked = true;
        for step in &open {
            if let Err(err) = step.make() {
                log::warn!("{tool} is not off: {step:?}: {err}");
                worked = false;
            }
        }
        if !worked {
            self.stuck.insert(tool.to_owned(), Instant::now());
        } else if ways.is_some() {
            self.stuck.remove(tool);
        }
        worked && !open.is_empty()
    }

    /// Ends the programs of this tool, and gives back the first one that was running.
    fn close(&mut self, tool: &str) -> Option<Trace> {
        let mut closed = None;
        let programs = self.eyes.programs();
        self.removers.retain(|pid, _| programs.iter().any(|program| program.pid == *pid));
        for program in programs {
            if program.trace.tool != tool || self.may_finish(&program) {
                continue;
            }
            match off::end(&program) {
                Ok(true) => closed = closed.or(Some(program.trace)),
                Ok(false) => {}
                Err(err) => {
                    let before = self.stuck.insert(tool.to_owned(), Instant::now());
                    if before.is_none() {
                        let Trace { name, place, .. } = &program.trace;
                        log::warn!("{name} does not close: {err} ({place})");
                    }
                }
            }
        }
        closed
    }

    /// True while a program takes its tool off this computer. What needs longer does something else.
    fn may_finish(&mut self, program: &Program) -> bool {
        program.is_remover()
            && self.removers.entry(program.pid).or_insert_with(Instant::now).elapsed() < REMOVES
    }

    /// The name of a tool for people.
    fn name_of(&self, tool: &str, wanted: &Wanted, programs: &[Program]) -> String {
        if let Some(added) = wanted.more.iter().find(|one| one.id == tool) {
            return added.name.clone();
        }
        let last = self.last.iter().flat_map(|last| &last.traces);
        let mut traces = programs.iter().map(|program| &program.trace).chain(last);
        match traces.find(|trace| trace.tool == tool) {
            Some(trace) => trace.name.clone(),
            None => match tool {
                look::REMOTE_DESKTOP => "Windows Remote Desktop".to_owned(),
                look::REMOTE_ASSISTANCE => "Windows Remote Assistance".to_owned(),
                _ => list::name_of(tool).to_owned(),
            },
        }
    }

    fn event(&self, event: Event) {
        log::info!("{} on this computer: {}", event.name, event.what);
        let event = Event {
            user: crate::platform::get_active_username(),
            place: event.place.chars().take(finds::LONGEST_PLACE).collect(),
            ..event
        };
        let mut desk = desk();
        desk.events.add(get_time(), event);
        desk.news = Some(Instant::now());
        keep("Events", &desk.events);
    }

    /// Begins a search when it is time, and takes the result of the last one.
    fn search(&mut self, wanted: &Wanted) {
        match self.search.take() {
            Some((number, search)) if search.is_finished() => match search.join() {
                Ok(look) => self.found(number, look),
                Err(_) => {
                    log::error!("The search for remote access tools broke off");
                    self.no_search = Some(Instant::now());
                }
            },
            Some(search) => self.search = Some(search),
            None => {
                let last = self.last.as_ref().map(|last| (last.at, last.scan));
                let due = is_due(get_time() / 1000, last, wanted.scan);
                if due && is_old(self.no_search.as_ref(), AGAIN) {
                    let search = std::thread::Builder::new().name("soni_tools_look".to_owned());
                    let more = wanted.more.clone();
                    match search.spawn(move || look::everywhere(more)) {
                        Ok(search) => self.search = Some((wanted.scan, search)),
                        Err(err) => {
                            log::error!("No search for remote access tools: {err}");
                            self.no_search = Some(Instant::now());
                        }
                    }
                }
            }
        }
        let searching = self.search.is_some();
        desk().searching = searching;
    }

    fn found(&mut self, scan: u64, look: Look) {
        let mut traces = look.traces;
        traces.truncate(MOST_TRACES);
        traces.iter_mut().for_each(|trace| trace.place = cut(&trace.place));
        let names: BTreeSet<&str> = traces.iter().map(|trace| trace.name.as_str()).collect();
        log::info!("Remote access tools on this computer: {names:?}");
        let last = Last {
            at: get_time() / 1000,
            scan,
            whole: look.whole,
            traces,
            visits: look.visits,
        };
        keep("Last", &last);
        self.last = Some(last);
        // What must be off is compared right after this, too.
        self.compared = None;
    }

    /// Keeps a running program that the last search did not find, for the time after it has ended.
    fn remember(&mut self, programs: &[Program]) {
        let Some(last) = self.last.as_mut() else {
            return;
        };
        let before = last.traces.len();
        for trace in programs.iter().map(|program| &program.trace).filter(|trace| is_find(trace)) {
            let place = cut(&trace.place);
            let is_known = last.traces.iter().any(|known| {
                known.tool == trace.tool && known.place.eq_ignore_ascii_case(&place)
            });
            if !is_known && last.traces.len() < MOST_TRACES {
                last.traces.push(Trace {
                    place,
                    what: What::File,
                    ..trace.clone()
                });
            }
        }
        if last.traces.len() != before {
            keep("Last", last);
        }
    }

    fn report(&mut self, wanted: &Wanted, programs: &[Program]) {
        let Some(last) = &self.last else {
            return;
        };
        let ways = look::windows_ways();
        let is_on = |tool: &str| ways.get(tool).map_or(false, |state| state == "on");
        let off: BTreeMap<&str, &str> = self
            .off
            .keys()
            .map(|tool| {
                let of_windows = [look::REMOTE_DESKTOP, look::REMOTE_ASSISTANCE];
                let on = of_windows.contains(&tool.as_str()) && is_on(tool);
                let state = match wanted.is_off(tool) {
                    // It is on its way back. Something did not work yet.
                    false => "back",
                    // A rule for the whole company can be stronger than the switch.
                    true if on || self.stuck.contains_key(tool) => "stuck",
                    true => "done",
                };
                (tool.as_str(), state)
            })
            .collect();
        let windows: BTreeMap<&str, Value> = ways
            .iter()
            .map(|(way, state)| {
                let runs = programs.iter().any(|program| program.trace.tool == *way);
                let state = if runs { "running" } else { state };
                let visit = last.visits.get(way).copied().unwrap_or_default();
                (way.as_str(), json!({"state": state, "visit": visit}))
            })
            .collect();
        // A tool that was taken off the list in the meantime.
        let is_over = |tool: &str| {
            tool.starts_with(list::ADDED) && !wanted.more.iter().any(|one| one.id == tool)
        };
        let running = programs.iter().map(|program| &program.trace);
        let traces = last.traces.iter().chain(running);
        let traces = traces.filter(|trace| is_find(trace) && !is_over(&trace.tool));
        let mut finds = finds::finds(traces, &last.visits);
        for find in &mut finds {
            // The last search can be from before it was turned off.
            if find["tool"].as_str().and_then(|tool| off.get(tool)) == Some(&"done") {
                find["auto"] = json!(false);
            }
        }
        let mut report = json!({
            "scan": last.scan,
            "at": last.at,
            "whole": last.whole,
            "finds": finds,
            "windows": windows,
            "off": off,
        });
        report["sum"] = json!(crate::soni_wake::sum(&report.to_string()));
        let mut desk = desk();
        if desk.report.as_ref().map(|old| &old["sum"]) != Some(&report["sum"]) {
            desk.report = Some(report);
            desk.news = Some(Instant::now());
        }
    }
}

/// Undoes all this, and gives back what did not work.
fn undo(tool: &str, mut steps: Vec<Step>) -> Vec<Step> {
    steps.retain(|step| match step.undo() {
        Ok(()) => false,
        Err(err) => {
            log::warn!("{tool} is not back as it was: {step:?}: {err}");
            true
        }
    });
    if steps.is_empty() {
        log::info!("{tool} may run again on this computer");
    }
    steps
}

/// Puts everything back and forgets the notes, because this app is about to leave this computer.
pub fn give_back() {
    let mut off: BTreeMap<String, Vec<Step>> = load("Off").unwrap_or_default();
    let put_back = |off: &mut BTreeMap<String, Vec<Step>>| {
        for (tool, steps) in off.iter_mut().filter(|(_, steps)| !steps.is_empty()) {
            *steps = undo(tool, std::mem::take(steps));
        }
    };
    put_back(&mut off);
    // There is nobody any more who could wait until everybody has signed in again.
    let left = off.values().flatten().filter_map(Step::person);
    let people: BTreeSet<String> = left.map(str::to_owned).collect();
    for person in people {
        match off::Person::open(&person) {
            // This part of the registry is closed again right after it.
            Ok(_open) => put_back(&mut off),
            Err(err) => log::warn!("The registry of a person does not open: {err}"),
        }
    }
    off.retain(|_, steps| !steps.is_empty());
    if let Err(err) = look::machine().delete_subkey_all(place_of_notes()) {
        log::info!("There are no notes about remote access tools: {err}");
    }
    if !off.is_empty() {
        // That belongs to somebody who is not signed in. This app goes on with it if it comes back.
        keep("Off", &off);
    }
}

/// Nobody needs more of a place, and the notes stay small.
fn cut(place: &str) -> String {
    place.chars().take(MOST_LETTERS).collect()
}

/// Windows' own programs have a line of their own.
fn is_find(trace: &Trace) -> bool {
    trace.tool != look::QUICK_ASSIST
}

fn event_about(what: &str, trace: &Trace) -> Event {
    Event {
        what: what.to_owned(),
        tool: trace.tool.clone(),
        name: trace.name.clone(),
        place: trace.place.clone(),
        ..Default::default()
    }
}

fn say(text: &str) {
    if let Err(err) = off::say(text) {
        log::info!("The message was not shown: {err}");
    }
}
