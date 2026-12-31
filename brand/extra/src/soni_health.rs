//! How busy this computer is: processor, memory, free disk space and the last restart. Measured
//! once a minute, told in one short line every five minutes. The console switches it on and off.
//!
//! While an administrator looks at the running programs, their names go along with each check-in,
//! with processor and memory. No window titles, no documents, no web addresses.

use hbb_common::sysinfo::{Disks, ProcessRefreshKind, System};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, VecDeque},
    sync::Mutex,
    time::{Duration, Instant},
};

const MINUTE: Duration = Duration::from_secs(60);
const MINUTES_IN_A_LINE: usize = 5;
/// One hour of lines waits here while the console cannot be reached.
const MOST_LINES: usize = 12;
/// A look at the programs ends by itself when the console does not ask again.
const LOOK: Duration = Duration::from_secs(60);
const MOST_PROGRAMS: usize = 200;
const MB: u64 = 1024 * 1024;

struct Line {
    n: u64,
    at: Instant,
    what: Value,
}

struct Lines {
    on: bool,
    /// Counts up with each start of the measuring, so an older one notices that it is over.
    round: u64,
    next: u64,
    waiting: VecDeque<Line>,
}

impl Lines {
    const fn new() -> Self {
        Self {
            on: false,
            round: 0,
            next: 1,
            waiting: VecDeque::new(),
        }
    }

    fn add(&mut self, what: Value) {
        self.waiting.push_back(Line {
            n: self.next,
            at: Instant::now(),
            what,
        });
        self.next += 1;
        if self.waiting.len() > MOST_LINES {
            self.waiting.pop_front();
        }
    }

    /// The age goes along instead of the time, because the clock of a computer can be wrong.
    fn tell(&self) -> Option<Value> {
        if !self.on || self.waiting.is_empty() {
            return None;
        }
        let lines = self.waiting.iter().map(|line| {
            let mut one = line.what.clone();
            one["n"] = json!(line.n);
            one["ago"] = json!(line.at.elapsed().as_secs());
            one
        });
        Some(Value::Array(lines.collect()))
    }

    fn arrived(&mut self, n: u64) {
        self.waiting.retain(|line| line.n > n);
    }
}

static LINES: Mutex<Lines> = Mutex::new(Lines::new());
static LOOK_AT: Mutex<Option<Look>> = Mutex::new(None);

struct Look {
    until: Instant,
    system: System,
}

fn open<T>(what: &'static Mutex<T>) -> std::sync::MutexGuard<'static, T> {
    what.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// The lines that the console does not have yet.
pub fn lines() -> Option<Value> {
    open(&LINES).tell()
}

/// What the console said: `on` to measure, `got` the last line that arrived there, `look` while
/// an administrator looks at the programs. A console that says nothing wants nothing.
pub fn hear(word: Option<&Value>) {
    let word = word.cloned().unwrap_or_default();
    let yes = |key: &str| word[key].as_bool().unwrap_or(false);
    look(yes("look"));
    let mut lines = open(&LINES);
    if let Some(n) = word["got"].as_u64() {
        lines.arrived(n);
    }
    if yes("on") == lines.on {
        return;
    }
    lines.on = yes("on");
    lines.round += 1;
    lines.waiting.clear();
    if lines.on {
        let round = lines.round;
        std::thread::spawn(move || measure(round));
    }
}

fn measure(round: u64) {
    let mut minutes: Vec<(f64, f64)> = Vec::new();
    let mut processor = Processor::new();
    let mut last = Instant::now();
    let mut first = true;
    loop {
        std::thread::sleep(MINUTE);
        if open(&LINES).round != round {
            return;
        }
        // The computer slept in between. Its first moments awake say nothing.
        let slept = last.elapsed() > MINUTE * 2;
        last = Instant::now();
        let busy = processor.busy();
        if slept {
            minutes.clear();
            continue;
        }
        let mut system = System::new();
        system.refresh_memory();
        minutes.push((
            busy,
            share(system.used_memory() as f64, system.total_memory() as f64),
        ));
        // The first line comes after one minute, so that a new computer does not look empty.
        if first || minutes.len() >= MINUTES_IN_A_LINE {
            let line = line(&minutes, system.total_memory(), system.uptime(), disks());
            open(&LINES).add(line);
            minutes.clear();
            first = false;
        }
    }
}

fn share(part: f64, whole: f64) -> f64 {
    if whole > 0. {
        (part * 100. / whole).clamp(0., 100.)
    } else {
        0.
    }
}

fn line(minutes: &[(f64, f64)], memory: u64, up: u64, disks: Vec<Value>) -> Value {
    let count = minutes.len().max(1) as f64;
    let average = |pick: fn(&(f64, f64)) -> f64| minutes.iter().map(pick).sum::<f64>() / count;
    json!({
        "cpu": average(|m| m.0).round(),
        "top": minutes.iter().map(|m| m.0).fold(0., f64::max).round(),
        "mem": average(|m| m.1).round(),
        "ram": memory / MB,
        "up": up,
        "disks": disks,
    })
}

/// The built-in disks. The one with the system is marked.
fn disks() -> Vec<Value> {
    let system = if cfg!(windows) {
        std::env::var("SystemDrive").unwrap_or("C:".to_owned())
    } else {
        "/".to_owned()
    };
    let mut seen: Vec<String> = Vec::new();
    let mut found = Vec::new();
    for disk in Disks::new_with_refreshed_list().list() {
        let place = disk.mount_point().to_string_lossy().to_string();
        let name = if cfg!(windows) {
            place.trim_end_matches('\\').to_uppercase()
        } else {
            place
        };
        let main = name.eq_ignore_ascii_case(&system);
        // On Windows only what has a letter, elsewhere only the disk with the system.
        let counts = main || (cfg!(windows) && name.len() == 2 && !disk.is_removable());
        if !counts || disk.total_space() < MB || seen.contains(&name) {
            continue;
        }
        seen.push(name.clone());
        found.push(json!({
            "name": name,
            "main": main,
            "free": disk.available_space() / MB,
            "size": disk.total_space() / MB,
        }));
    }
    found
}

/// How busy the processor was since the last question, in percent.
struct Processor {
    #[cfg(windows)]
    last: (u64, u64),
    #[cfg(not(windows))]
    system: System,
}

#[cfg(windows)]
impl Processor {
    fn new() -> Self {
        Self {
            last: Self::times(),
        }
    }

    fn busy(&mut self) -> f64 {
        let now = Self::times();
        let idle = now.0.saturating_sub(self.last.0) as f64;
        let all = now.1.saturating_sub(self.last.1) as f64;
        self.last = now;
        if all > 0. {
            100. - share(idle, all)
        } else {
            0.
        }
    }

    /// The time without work and the whole time, of all cores together.
    fn times() -> (u64, u64) {
        use windows::Win32::{Foundation::FILETIME, System::Threading::GetSystemTimes};
        let (mut idle, mut kernel, mut user) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        let ok = unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) };
        if ok.is_err() {
            return (0, 0);
        }
        let number = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
        // The time without work is a part of "kernel".
        (number(idle), number(kernel) + number(user))
    }
}

#[cfg(not(windows))]
impl Processor {
    fn new() -> Self {
        let mut system = System::new();
        system.refresh_cpu_usage();
        Self { system }
    }

    fn busy(&mut self) -> f64 {
        self.system.refresh_cpu_usage();
        self.system.global_cpu_info().cpu_usage() as f64
    }
}

fn look(wanted: bool) {
    let mut look = open(&LOOK_AT);
    if !wanted {
        *look = None;
        return;
    }
    let until = Instant::now() + LOOK;
    match look.as_mut() {
        Some(look) => look.until = until,
        None => {
            // How much of the processor a program uses shows only between two looks.
            let mut system = System::new();
            system.refresh_processes_specifics(ProcessRefreshKind::new().with_cpu());
            *look = Some(Look { until, system });
        }
    }
}

pub fn looked_at() -> bool {
    open(&LOOK_AT)
        .as_ref()
        .map_or(false, |look| look.until > Instant::now())
}

/// The running programs, only while an administrator looks at them.
pub fn programs() -> Option<Value> {
    let mut look = open(&LOOK_AT);
    if look.as_ref()?.until <= Instant::now() {
        *look = None;
        return None;
    }
    let system = &mut look.as_mut()?.system;
    system.refresh_processes_specifics(ProcessRefreshKind::new().with_cpu());
    let cores = num_cpus::get().max(1) as f64;
    let running = system
        .processes()
        .iter()
        // Number 0 on Windows is the time without work.
        .filter(|(pid, _)| pid.as_u32() != 0)
        .map(|(_, p)| (p.name().to_owned(), p.cpu_usage() as f64 / cores, p.memory()));
    Some(together(running))
}

/// Programs with the same name in one line, the busiest first.
fn together(running: impl Iterator<Item = (String, f64, u64)>) -> Value {
    let mut by_name: HashMap<String, (u32, f64, u64)> = HashMap::new();
    for (name, processor, memory) in running {
        let name: String = name.chars().take(80).collect();
        let one = by_name.entry(name).or_default();
        one.0 += 1;
        one.1 += processor;
        one.2 += memory;
    }
    let mut list: Vec<_> = by_name.into_iter().collect();
    list.sort_by(|(a_name, a), (b_name, b)| {
        let tenth = |x: f64| (x * 10.).round() as i64;
        (tenth(b.1), b.2, a_name).cmp(&(tenth(a.1), a.2, b_name))
    });
    let list = list.into_iter().take(MOST_PROGRAMS);
    Value::Array(
        list.map(|(name, (count, processor, memory))| {
            json!({
                "name": name,
                "count": count,
                "cpu": (processor.clamp(0., 100.) * 10.).round() / 10.,
                "mem": memory / MB,
            })
        })
        .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soni_health_line_has_averages_and_the_highest_minute() {
        let line = line(&[(10., 40.), (90., 41.), (20., 42.)], 8192 * MB, 77, vec![]);
        assert_eq!(line["cpu"], 40.);
        assert_eq!(line["top"], 90.);
        assert_eq!(line["mem"], 41.);
        assert_eq!(line["ram"], 8192);
        assert_eq!(line["up"], 77);
    }

    #[test]
    fn soni_health_lines_wait_until_they_arrived() {
        let mut lines = Lines::new();
        lines.add(json!({"cpu": 1}));
        assert_eq!(lines.tell(), None, "nothing is told while it is off");
        lines.on = true;
        lines.add(json!({"cpu": 2}));
        let told = lines.tell().unwrap_or_default();
        assert_eq!(told[0]["n"], 1);
        assert_eq!(told[1]["cpu"], 2);
        assert_eq!(told[1]["ago"], 0);
        lines.arrived(1);
        assert_eq!(lines.waiting.len(), 1);
        for _ in 0..20 {
            lines.add(json!({}));
        }
        assert_eq!(lines.waiting.len(), MOST_LINES);
        lines.arrived(1000);
        assert_eq!(lines.tell(), None);
    }

    #[test]
    fn soni_health_puts_programs_with_one_name_together() {
        let list = together(
            vec![
                ("b.exe".to_owned(), 0.02, 10 * MB),
                ("a.exe".to_owned(), 0.04, 10 * MB),
                ("web.exe".to_owned(), 3.04, 200 * MB),
                ("web.exe".to_owned(), 4.02, 300 * MB),
                ("big.exe".to_owned(), 0., 900 * MB),
            ]
            .into_iter(),
        );
        let names: Vec<_> = list
            .as_array()
            .map(|l| l.iter().map(|p| p["name"].as_str().unwrap_or("")).collect())
            .unwrap_or_default();
        assert_eq!(names, ["web.exe", "big.exe", "a.exe", "b.exe"]);
        assert_eq!(list[0]["count"], 2);
        assert_eq!(list[0]["cpu"], 7.1);
        assert_eq!(list[0]["mem"], 500);
    }

    #[test]
    fn soni_health_measures_this_computer() {
        let mut processor = Processor::new();
        std::thread::sleep(Duration::from_millis(300));
        assert!((0. ..=100.).contains(&processor.busy()));
        let disks = disks();
        assert!(disks.iter().all(|d| d["size"].as_u64() > d["free"].as_u64()));
        assert_eq!(disks.iter().filter(|d| d["main"] == true).count(), 1);
        look(true);
        assert!(looked_at());
        let programs = programs().unwrap_or_default();
        assert!(programs.as_array().map_or(0, |l| l.len()) > 0);
        let known = ["name", "count", "cpu", "mem"];
        assert!(programs[0].as_object().map_or(false, |p| p.keys().all(|k| known.contains(&k.as_str()))));
        look(false);
        assert!(!looked_at());
        assert!(super::programs().is_none());
    }
}
