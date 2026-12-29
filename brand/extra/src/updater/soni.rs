//! Updates from the Soni Desktop panel. The updater of the base program stays switched off.
//!
//! The background service asks the panel once a day for a newer version, and at once when an
//! administrator presses "Update now" in the panel. It installs only what our own key has
//! signed, and never while somebody is connected.
//!
//! Only Windows updates by itself. A Mac binds its permissions to the exact file of an app
//! that has no paid signature, so nobody could reach a Mac any more after such an update.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use super::{
    current_update_arch, current_update_platform, ensure_verified_update_artifact,
    has_no_active_conns,
};
use hbb_common::{
    anyhow::{anyhow, Context},
    bail,
    base64::{engine::general_purpose::STANDARD, Engine as _},
    config::{Config, Status},
    log, rand,
    sodiumoxide::{
        self,
        crypto::sign::{verify_detached, PublicKey, Signature},
    },
    timeout, tokio, ResultType,
};
use serde_derive::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{
        mpsc::{channel, Receiver, RecvTimeoutError, Sender},
        Mutex, OnceLock,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// When this version was made: YYYYMMDDHHMM in UTC. apply-brand.py puts the number in.
pub(crate) const BUILD: u64 = 0;

const APP: &str = "Soni Desktop";
const SIGNED_FOR: &[u8] = b"soni-desktop update note v1\n";
// The other half of this key is only with the person who publishes. See ci/sign-update.py.
const OUR_KEY: [u8; 32] = [
    51, 67, 53, 1, 225, 219, 48, 230, 187, 0, 103, 156, 170, 180, 187, 66, 216, 25, 112, 174, 21,
    182, 143, 171, 182, 221, 29, 136, 217, 98, 160, 148,
];
const PATH: &str = "/api/app-update";
const FILE_START: &str = "sonidesktop-";
const TRIED: &str = "soni-update-tried";
const MAX_TRIES: u32 = 3;
const PANEL_TIMEOUT: u64 = 60_000;

// In seconds.
const AFTER_START: u64 = 60;
const DAY: u64 = 24 * 60 * 60;
const AFTER_A_PROBLEM: u64 = 30 * 60;
const SOMEBODY_IS_CONNECTED: u64 = 2 * 60;
const LOOK_AT_THE_CLOCK: u64 = 10 * 60;

static ORDERS: OnceLock<Sender<String>> = OnceLock::new();

/// Starts the daily check. The background service calls this once.
pub(crate) fn start() {
    let (sender, orders) = channel();
    if ORDERS.set(sender).is_ok() {
        std::thread::spawn(move || watch(orders));
    }
}

/// An administrator pressed "Update now". The panel repeats the order with every answer until
/// this computer has the new version, so only the first one of the same order counts.
pub(crate) fn wake(order: &str) {
    static LAST: Mutex<String> = Mutex::new(String::new());
    let Some(orders) = ORDERS.get() else {
        return;
    };
    let mut last = LAST.lock().unwrap();
    if !order.is_empty() && *last != order && orders.send(order.to_owned()).is_ok() {
        *last = order.to_owned();
    }
}

fn watch(orders: Receiver<String>) {
    let mut order = String::new();
    // Not all computers at the same moment after the power was gone.
    let mut next = now() + AFTER_START + rand::random::<u64>() % AFTER_START;
    loop {
        let left = seconds_left(next, now());
        match orders.recv_timeout(Duration::from_secs(left.min(LOOK_AT_THE_CLOCK))) {
            Ok(new) => order = new,
            Err(RecvTimeoutError::Timeout) if seconds_left(next, now()) > 0 => continue,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let wait = look(&order).unwrap_or_else(|err| {
            log::warn!("The check for a new version did not work: {err:#}");
            AFTER_A_PROBLEM
        });
        next = now() + wait;
    }
}

/// Asks the panel and installs what it offers. Returns the seconds until the next look.
fn look(order: &str) -> ResultType<u64> {
    let server = crate::common::get_api_server(
        Config::get_option("api-server"),
        Config::get_option("custom-rendezvous-server"),
    );
    if server.is_empty() || crate::common::is_public(&server) {
        return Ok(DAY);
    }
    let tried = Tried::load();
    let question = json!({
        "id": Config::get_id(),
        "uuid": crate::encode64(hbb_common::get_uuid()),
        "platform": current_update_platform(),
        "arch": current_update_arch(),
        "build": BUILD,
        // So that the panel can say that an update did not finish here.
        "tried": tried.build,
        "tries": tried.times,
    });
    let answer = ask(format!("{server}{PATH}"), question.to_string())?;
    let Some(offer) = read_offer(&answer)? else {
        remove_old_files(&std::env::temp_dir());
        return Ok(DAY);
    };
    let note = read_note(&offer, &OUR_KEY)?;
    if !note.is_newer_than(BUILD) {
        return Ok(DAY);
    }
    if let Some(wait) = tried.wait(note.build, order, now()) {
        return Ok(wait);
    }
    if !is_quiet() {
        return Ok(SOMEBODY_IS_CONNECTED);
    }
    let file = std::env::temp_dir().join(format!("{FILE_START}{}.exe", note.build));
    ensure_verified_update_artifact(
        &format!("{server}{}", offer.link),
        &file,
        note.size,
        &note.sha256,
    )?;
    // Somebody may have come in during the download. The file stays for the next look.
    if !is_quiet() {
        return Ok(SOMEBODY_IS_CONNECTED);
    }
    log::info!("The new version {} is being installed", note.build);
    tried.next(note.build, order, now()).save()?;
    install(&file, &note);
    Ok(AFTER_A_PROBLEM)
}

/// Nobody is connected, and the recording of the last visit has reached the panel.
fn is_quiet() -> bool {
    has_no_active_conns() && !crate::soni_recording::is_busy()
}

#[tokio::main(flavor = "current_thread")]
async fn ask(url: String, body: String) -> ResultType<String> {
    timeout(PANEL_TIMEOUT, crate::common::post_request(url, body, "")).await?
}

/// The installer stops this service, puts the new files in place and starts it again.
#[cfg(target_os = "windows")]
fn install(file: &PathBuf, note: &Note) {
    super::update_new_version(false, &note.version, file, &note.sha256);
}

#[cfg(not(target_os = "windows"))]
fn install(_file: &PathBuf, _note: &Note) {}

fn remove_old_files(folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_str().map_or(false, is_our_file) {
            super::remove_update_file(&entry.path());
        }
    }
}

fn is_our_file(name: &str) -> bool {
    name.strip_prefix(FILE_START)
        .and_then(|rest| rest.strip_suffix(".exe"))
        .map_or(false, |build| build.len() == 12 && build.bytes().all(|b| b.is_ascii_digit()))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

// The clock decides, because a timer stands still while the computer sleeps.
fn seconds_left(next: u64, now: u64) -> u64 {
    let left = next.saturating_sub(now);
    // More than a day means that somebody has set the clock back.
    if left > DAY {
        0
    } else {
        left
    }
}

/// What the panel answers when there is a newer version for this computer.
#[derive(Debug, Deserialize)]
struct Offer {
    note: String,
    sign: String,
    link: String,
}

fn read_offer(answer: &str) -> ResultType<Option<Offer>> {
    let answer: Value = serde_json::from_str(answer).context("The panel did not answer")?;
    if let Some(error) = answer.get("error") {
        bail!("The panel said: {error}");
    }
    if answer.get("note").is_none() {
        return Ok(None);
    }
    let offer: Offer = serde_json::from_value(answer)?;
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_./".contains(&b);
    if !offer.link.starts_with("/api/") || !offer.link.bytes().all(plain) {
        bail!("The link does not lead to our server");
    }
    Ok(Some(offer))
}

/// What our key has signed for.
#[derive(Debug, Deserialize)]
struct Note {
    app: String,
    platform: String,
    arch: String,
    build: u64,
    version: String,
    size: u64,
    sha256: String,
}

impl Note {
    fn is_newer_than(&self, build: u64) -> bool {
        self.app == APP
            && self.platform == current_update_platform()
            && self.arch == current_update_arch()
            && self.build > build
    }
}

fn read_note(offer: &Offer, key: &[u8; 32]) -> ResultType<Note> {
    sodiumoxide::init().map_err(|_| anyhow!("The signature cannot be checked"))?;
    let sign = STANDARD.decode(&offer.sign)?;
    let sign = Signature::from_bytes(&sign).map_err(|_| anyhow!("This is not a signature"))?;
    let signed = [SIGNED_FOR, offer.note.as_bytes()].concat();
    if !verify_detached(&sign, &signed, &PublicKey(*key)) {
        bail!("The new version is not signed by us");
    }
    Ok(serde_json::from_str(&offer.note)?)
}

/// What was tried last. It is kept over a restart: otherwise a version that cannot be
/// installed would stop and start the service of this computer again and again.
#[derive(Debug, Default, PartialEq, Deserialize, Serialize)]
struct Tried {
    build: u64,
    order: String,
    times: u32,
    at: u64,
}

impl Tried {
    fn load() -> Self {
        let tried: Self = serde_json::from_str(&Status::get(TRIED)).unwrap_or_default();
        // An update that worked does not count any more.
        if tried.build > BUILD {
            tried
        } else {
            Self::default()
        }
    }

    fn save(&self) -> ResultType<()> {
        Status::set(TRIED, serde_json::to_string(self)?);
        Ok(())
    }

    fn is_same(&self, build: u64, order: &str) -> bool {
        self.build == build && (order.is_empty() || order == self.order)
    }

    /// The seconds until this version may be tried, or nothing when it may be tried now.
    /// A newer version and a new press of the button start again from zero.
    fn wait(&self, build: u64, order: &str, now: u64) -> Option<u64> {
        if !self.is_same(build, order) {
            return None;
        }
        if self.times >= MAX_TRIES {
            return Some(DAY);
        }
        let since = now.abs_diff(self.at);
        (since < AFTER_A_PROBLEM).then(|| AFTER_A_PROBLEM - since)
    }

    fn next(&self, build: u64, order: &str, now: u64) -> Self {
        let times = if self.is_same(build, order) {
            self.times + 1
        } else {
            1
        };
        let order = if order.is_empty() {
            self.order.clone()
        } else {
            order.to_owned()
        };
        Self {
            build,
            order,
            times,
            at: now,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hbb_common::sodiumoxide::crypto::sign::{gen_keypair, sign_detached, SecretKey};

    fn note(build: u64) -> String {
        let (platform, arch) = (current_update_platform(), current_update_arch());
        format!(
            r#"{{"app":"Soni Desktop","platform":"{platform}","arch":"{arch}","build":{build},"version":"1.5.5","size":3,"sha256":"aa"}}"#
        )
    }

    fn offer(note: &str, context: &[u8], key: &SecretKey) -> Offer {
        let sign = sign_detached(&[context, note.as_bytes()].concat(), key);
        Offer {
            note: note.to_owned(),
            sign: STANDARD.encode(sign.to_bytes()),
            link: "/api/app-update/file".to_owned(),
        }
    }

    #[test]
    fn only_our_key_counts() {
        let (public, secret) = gen_keypair();
        let good = offer(&note(5), SIGNED_FOR, &secret);
        assert_eq!(read_note(&good, &public.0).unwrap().build, 5);
        assert!(read_note(&good, &gen_keypair().0 .0).is_err());
        assert!(read_note(&good, &OUR_KEY).is_err());
        // The same key for something else.
        assert!(read_note(&offer(&note(5), b"other\n", &secret), &public.0).is_err());
        // Changed after it was signed.
        let mut changed = offer(&note(5), SIGNED_FOR, &secret);
        changed.note = changed.note.replace("\"aa\"", "\"bb\"");
        assert!(read_note(&changed, &public.0).is_err());
        for sign in ["", "AAAA", "not base64!"] {
            let mut broken = offer(&note(5), SIGNED_FOR, &secret);
            broken.sign = sign.to_owned();
            assert!(read_note(&broken, &public.0).is_err());
        }
    }

    #[test]
    fn only_a_newer_version_for_this_kind_of_computer() {
        let read = |text: &str| serde_json::from_str::<Note>(text).unwrap();
        assert!(read(&note(5)).is_newer_than(4));
        assert!(!read(&note(5)).is_newer_than(5));
        assert!(!read(&note(5)).is_newer_than(6));
        assert!(!read(&note(5).replace("Soni Desktop", "Other")).is_newer_than(4));
        assert!(!read(&note(5).replace(current_update_platform(), "toaster")).is_newer_than(4));
        assert!(!read(&note(5).replace(current_update_arch(), "z80")).is_newer_than(4));
    }

    #[test]
    fn the_panel_answers_with_an_offer_or_with_nothing() {
        assert!(read_offer("{}").unwrap().is_none());
        let good = r#"{"note":"n","sign":"s","link":"/api/app-update/a_b-c.1"}"#;
        assert_eq!(read_offer(good).unwrap().unwrap().link, "/api/app-update/a_b-c.1");
        for link in ["", "//evil.example/x", "https://evil.example/", "/api/x?y", "/api/@x:1"] {
            let bad = json!({"note": "n", "sign": "s", "link": link}).to_string();
            assert!(read_offer(&bad).is_err(), "{link}");
        }
        for answer in ["", "Not found", r#"{"error":"closed"}"#, r#"{"note":"n"}"#] {
            assert!(read_offer(answer).is_err(), "{answer}");
        }
    }

    #[test]
    fn a_version_that_does_not_work_is_not_tried_for_ever() {
        let mut tried = Tried::default();
        let mut time = 1_000_000;
        for times in 1..=MAX_TRIES {
            assert_eq!(tried.wait(7, "first", time), None);
            tried = tried.next(7, "first", time);
            assert_eq!(tried.times, times);
            time += AFTER_A_PROBLEM;
        }
        assert_eq!(tried.wait(7, "first", time), Some(DAY));
        // The daily check has no order. It does not start from zero.
        assert_eq!(tried.wait(7, "", time), Some(DAY));
        assert_eq!(tried.wait(7, "second", time), None);
        assert_eq!(tried.wait(8, "", time), None);
        assert_eq!(tried.next(8, "", time).times, 1);
        assert_eq!(tried.next(7, "second", time).times, 1);
        assert_eq!(tried.next(7, "", time).order, "first");
    }

    #[test]
    fn half_an_hour_lies_between_two_tries() {
        let tried = Tried::default().next(7, "a", 5_000);
        assert_eq!(tried.wait(7, "a", 5_000), Some(AFTER_A_PROBLEM));
        assert_eq!(tried.wait(7, "a", 5_010), Some(AFTER_A_PROBLEM - 10));
        assert_eq!(tried.wait(7, "a", 5_000 + AFTER_A_PROBLEM), None);
        // Somebody has set the clock back.
        assert_eq!(tried.wait(7, "a", 100), None);
    }

    #[test]
    fn a_wrong_clock_does_not_stop_the_checks() {
        assert_eq!(seconds_left(100, 40), 60);
        assert_eq!(seconds_left(100, 100), 0);
        assert_eq!(seconds_left(100, 500), 0);
        assert_eq!(seconds_left(100 + DAY, 100), DAY);
        assert_eq!(seconds_left(101 + DAY, 100), 0);
    }

    #[test]
    fn only_our_own_downloads_are_removed() {
        assert!(is_our_file("sonidesktop-123456789012.exe"));
        for name in [
            "sonidesktop-verified-1-2.exe",
            "sonidesktop-12.exe",
            "sonidesktop-123456789012.exe.part",
            "other-123456789012.exe",
        ] {
            assert!(!is_our_file(name), "{name}");
        }
    }
}