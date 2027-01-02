//! tools-try.exe <folder> [seconds]: plays the console for the search for remote access tools.
//! tools-try.exe --back: puts everything back, as when the app is taken off the computer.
//!
//! It reads what the console wants from <folder>\want.json whenever that file changes ("silent"
//! instead of JSON: the console cannot be reached; "nothing": it does not know about tools), and
//! writes each report to <folder>\report.json and each event to the screen. "console": the real
//! one answers, through a program that carries <folder>\told.json there and brings answer.json.

#[path = "../../../brand/extra/src/soni_tools/mod.rs"]
mod soni_tools;

pub mod soni_wake {
    pub fn sum(text: &str) -> String {
        use sha2::{Digest, Sha256};
        let sum = Sha256::digest(text.as_bytes());
        sum.iter().take(8).map(|b| format!("{b:02x}")).collect()
    }
}

pub mod platform {
    pub fn is_installed() -> bool {
        true
    }
    pub fn is_root() -> bool {
        true
    }
    /// The person at the screen, as in the app: the service itself runs as SYSTEM.
    #[cfg(windows)]
    pub fn get_active_username() -> String {
        use windows::{core::PWSTR, Win32::System::RemoteDesktop::*};
        let (mut name, mut size) = (PWSTR::null(), 0);
        unsafe {
            let session = WTSGetActiveConsoleSessionId();
            if WTSQuerySessionInformationW(None, session, WTSUserName, &mut name, &mut size).is_err() {
                return std::env::var("USERNAME").unwrap_or_default();
            }
            let text = name.to_string().unwrap_or_default();
            WTSFreeMemory(name.0 as _);
            text
        }
    }
    #[cfg(not(windows))]
    pub fn get_active_username() -> String {
        String::new()
    }
    pub fn get_install_info() -> (String, String, String, String) {
        let folder = r"C:\Program Files\SoniDesktop";
        (String::new(), folder.to_owned(), String::new(), format!(r"{folder}\SoniDesktop.exe"))
    }
}

pub fn get_app_name() -> String {
    "SoniToolsTry".to_owned()
}

#[cfg(not(windows))]
fn main() {
    println!("This program is for Windows.");
}

#[cfg(windows)]
fn main() {
    use serde_json::{json, Value};
    use std::time::{Duration, Instant};

    let mut words = std::env::args().skip(1);
    let first = words.next().expect("a folder");
    if first == "--back" {
        return soni_tools::give_back();
    }
    let folder = std::path::PathBuf::from(first);
    let most = words.next().and_then(|n| n.parse().ok()).unwrap_or(u64::MAX);
    let start = Instant::now();
    let (mut have, mut got) = (String::new(), 0);
    let mut searching = false;
    let mut round = 0;
    while start.elapsed() < Duration::from_secs(most) {
        let want = std::fs::read_to_string(folder.join("want.json")).unwrap_or_default();
        // What the console has is a part of its answer, so the report of this round is old by now.
        let told = soni_tools::tell();
        match want.trim() {
            "silent" => {}
            "nothing" | "" => soni_tools::hear(None),
            "console" => {
                round += 1;
                let text = json!({"round": round, "tools": told}).to_string();
                std::fs::write(folder.join("told.new"), text).unwrap();
                std::fs::rename(folder.join("told.new"), folder.join("told.json")).unwrap();
                // Without an answer it hears nothing, as when the console cannot be reached.
                let until = Instant::now() + Duration::from_secs(10);
                while Instant::now() < until {
                    let text = std::fs::read_to_string(folder.join("answer.json")).unwrap_or_default();
                    let answer: Value = serde_json::from_str(&text).unwrap_or_default();
                    if answer["round"] == json!(round) {
                        soni_tools::hear(answer.get("tools").filter(|word| !word.is_null()));
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
            want => {
                if let Some(told) = &told {
                    let at = start.elapsed().as_secs();
                    if told["searching"] != json!(searching) {
                        searching = !searching;
                        println!("{at:4} s searching: {searching}");
                    }
                    if let Some(report) = told.get("report") {
                        have = told["sum"].as_str().unwrap_or_default().to_owned();
                        let text = serde_json::to_string_pretty(report).unwrap();
                        std::fs::write(folder.join("report.json"), text).unwrap();
                        println!("{at:4} s report {have}: {report}");
                    }
                    for event in told["events"].as_array().into_iter().flatten() {
                        got = got.max(event["n"].as_i64().unwrap_or_default());
                        println!("{at:4} s event {event}");
                    }
                }
                let mut word: Value = serde_json::from_str(want).unwrap_or_default();
                word["have"] = json!(have);
                word["got"] = json!(got);
                soni_tools::hear(Some(&word));
            }
        }
        let pause = if soni_tools::hurry() { 300 } else { 1000 };
        std::thread::sleep(Duration::from_millis(pause));
    }
}
