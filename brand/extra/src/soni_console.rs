//! What the console asks of this computer between two check-ins, and what this computer tells
//! it: how busy it is, whether it can be woken from outside, the names of the running programs
//! while an administrator looks at them, and which other remote access tools it has.
//!
//! The console decides what it wants. Without a word from it nothing is measured and nothing
//! is told.

use hbb_common::{config::Status, log};
use serde_derive::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, VecDeque},
    sync::Mutex,
};

/// So many orders are remembered, to follow each one only once.
const REMEMBER: usize = 50;

/// Under this word the status file keeps what people here call this computer.
const NAME: &str = "soni_name";

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Order {
    pub n: i64,
    pub kind: String,
    #[serde(default)]
    pub data: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct Answer {
    n: i64,
    ok: bool,
    note: String,
}

struct Desk {
    seen: VecDeque<i64>,
    answers: Vec<Answer>,
    /// So many of the answers were in the last check-in.
    told: usize,
}

impl Desk {
    const fn new() -> Self {
        Self {
            seen: VecDeque::new(),
            answers: Vec::new(),
            told: 0,
        }
    }

    /// True for an order that was not here before.
    fn is_new(&mut self, n: i64) -> bool {
        if self.seen.contains(&n) {
            return false;
        }
        self.seen.push_back(n);
        if self.seen.len() > REMEMBER {
            self.seen.pop_front();
        }
        true
    }

    fn tell(&mut self) -> Option<Value> {
        self.told = self.answers.len();
        if self.answers.is_empty() {
            return None;
        }
        Some(json!(self.answers))
    }

    /// The last check-in arrived, so these answers are known there now.
    fn heard(&mut self) {
        let told = self.told.min(self.answers.len());
        self.answers.drain(..told);
        self.told = 0;
    }
}

static DESK: Mutex<Desk> = Mutex::new(Desk::new());

fn desk() -> std::sync::MutexGuard<'static, Desk> {
    DESK.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// Puts into the check-in what the console wants to know.
pub fn tell(check_in: &mut Value) {
    if let Some(done) = desk().tell() {
        check_in["done"] = done;
    }
    if let Some(lines) = crate::soni_health::lines() {
        check_in["health"] = lines;
    }
    if let Some(programs) = crate::soni_health::programs() {
        check_in["programs"] = programs;
    }
    if let Some(state) = crate::soni_wake::news() {
        check_in["wake"] = state;
    }
    check_in["let"] = crate::soni_help::told();
    #[cfg(windows)]
    if let Some(tools) = crate::soni_tools::tell() {
        check_in["tools"] = tools;
    }
    #[cfg(windows)]
    crate::soni_safemode::visited();
}

/// Reads the console's answer to a check-in.
pub fn hear(answer: &mut HashMap<&str, Value>) {
    desk().heard();
    keep_name(answer.remove("name"));
    crate::soni_health::hear(answer.remove("health").as_ref());
    crate::soni_wake::hear(answer.remove("wake").as_ref());
    crate::soni_help::hear(answer.remove("help").as_ref());
    #[cfg(windows)]
    crate::soni_tools::hear(answer.remove("tools").as_ref());
    let orders = answer.remove("orders").unwrap_or_default();
    for order in serde_json::from_value::<Vec<Order>>(orders).unwrap_or_default() {
        if desk().is_new(order.n) {
            std::thread::spawn(move || follow(order));
        }
    }
}

/// Keeps the name that this computer has in the console. An empty text means that it has none.
fn keep_name(name: Option<Value>) {
    if let Some(Value::String(name)) = name {
        Status::set(NAME, name);
    }
}

/// What people here call this computer, when the console has a name for it. A visitor sees it
/// instead of the computer name.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn name() -> Option<String> {
    Some(Status::get(NAME)).filter(|name| !name.is_empty())
}

/// True while the console waits for something, so the next check-in should not take a while.
pub fn hurry() -> bool {
    #[cfg(windows)]
    if crate::soni_tools::hurry() {
        return true;
    }
    !desk().answers.is_empty() || crate::soni_health::looked_at() || crate::soni_help::hurry()
}

fn follow(order: Order) {
    log::info!("The console asks: {} ({})", order.kind, order.n);
    let result = match order.kind.as_str() {
        "wake" => crate::soni_wake::send(&order.data),
        _ => Err(hbb_common::anyhow::anyhow!("unknown")),
    };
    let answer = match result {
        Ok(note) => Answer {
            n: order.n,
            ok: true,
            note,
        },
        Err(err) => {
            log::warn!("{} ({}) did not work: {err}", order.kind, order.n);
            Answer {
                n: order.n,
                ok: false,
                note: err.to_string().chars().take(200).collect(),
            }
        }
    };
    desk().answers.push(answer);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(n: i64) -> Answer {
        Answer {
            n,
            ok: true,
            note: "".to_owned(),
        }
    }

    #[test]
    fn soni_console_follows_each_order_once() {
        let mut desk = Desk::new();
        assert!(desk.is_new(1));
        assert!(!desk.is_new(1));
        for n in 2..=(REMEMBER as i64 + 1) {
            assert!(desk.is_new(n));
        }
        assert_eq!(desk.seen.len(), REMEMBER);
    }

    #[test]
    fn soni_console_keeps_an_answer_until_the_console_has_it() {
        let mut desk = Desk::new();
        assert_eq!(desk.tell(), None);
        desk.answers.push(answer(7));
        assert_eq!(desk.tell(), Some(json!([{"n": 7, "ok": true, "note": ""}])));
        // The check-in did not arrive, so the answer goes along once more.
        assert!(desk.tell().is_some());
        // This one came in while the check-in was on its way.
        desk.answers.push(answer(8));
        desk.heard();
        assert_eq!(desk.answers, vec![answer(8)]);
        desk.heard();
        assert_eq!(desk.answers, vec![answer(8)]);
    }

    #[test]
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    fn soni_console_keeps_the_name_of_this_computer() {
        keep_name(Some(json!("Front desk")));
        assert_eq!(name().as_deref(), Some("Front desk"));
        // An older console says nothing about it.
        keep_name(None);
        assert_eq!(name().as_deref(), Some("Front desk"));
        // An administrator took the name away.
        keep_name(Some(json!("")));
        assert_eq!(name(), None);
    }

    #[test]
    fn soni_console_reads_orders_with_and_without_data() {
        let orders: Vec<Order> = serde_json::from_value(json!([
            {"n": 3, "kind": "wake", "data": {"macs": ["00:11:22:33:44:55"]}},
            {"n": 4, "kind": "other"},
        ]))
        .unwrap();
        assert_eq!(orders[0].data["macs"][0], "00:11:22:33:44:55");
        assert_eq!(orders[1].data, Value::Null);
    }
}
