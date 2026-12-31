//! The "Soni Desktop Printer" of a computer that is being helped.
//!
//! While somebody is connected who may print, this computer has one more printer. What is
//! printed on it comes out of a printer next to the person who is working here from far away.
//! Windows' own driver writes the document into a pipe of this program, not into a file. So
//! Windows asks nothing, and the document is never on the disk here.
//!
//! The panel says at every check-in which visits may print.
#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(windows)]
mod port;
#[cfg(all(windows, feature = "flutter"))]
mod service;

#[cfg(windows)]
pub use port::user_of;
#[cfg(all(windows, feature = "flutter"))]
pub use service::new;

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

/// The name that people see in the list of printers and in the list of the panel.
pub const NAME: &str = "Soni Desktop Printer";
/// The first version of the app that can print these documents.
pub const SINCE: &str = "1.5.8";
/// How long a document waits for the answer on the other side.
pub const KEPT: Duration = Duration::from_secs(600);

// What the visitor reads when a document is not printed.
pub const SWITCHED_OFF: &str =
    "Printing from this computer is switched off for you. An administrator can switch it on.";
pub const WRONG_APP: &str =
    "This works only when you sit at a Windows computer with Soni Desktop 1.5.8 or newer.";
pub const TOO_LARGE: &str = "The document is too large. Please print it in parts.";
pub const TOO_LATE: &str = "The document is no longer there. Please print it again.";

/// The visits that may print, as the panel said at the last check-in.
static MAY: Mutex<Vec<i32>> = Mutex::new(Vec::new());
/// When a visitor last clicked or typed something.
static WORKED: Mutex<Vec<(i32, Instant)>> = Mutex::new(Vec::new());

fn lock<T>(list: &Mutex<T>) -> MutexGuard<'_, T> {
    list.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Takes over the list of the panel. Nothing in it means that nobody may print.
pub fn allow(visits: Vec<i32>) {
    *lock(&MAY) = visits;
}

pub fn may(visit: i32) -> bool {
    lock(&MAY).contains(&visit)
}

/// The visitor clicked or typed something here.
pub fn worked(visit: i32) {
    let now = Instant::now();
    let mut list = lock(&WORKED);
    match list.iter_mut().find(|(v, _)| *v == visit) {
        Some((_, last)) => *last = now,
        None => list.push((visit, now)),
    }
}

pub fn ended(visit: i32) {
    lock(&MAY).retain(|v| *v != visit);
    lock(&WORKED).retain(|(v, _)| *v != visit);
}

/// The visitor who is working here: the one who clicked or typed something last.
pub fn at_work() -> Option<i32> {
    let list = lock(&WORKED);
    list.iter().max_by_key(|(_, at)| *at).map(|(v, _)| *v)
}

/// Who gets a document: the visitor who was at work when it began, and nobody else when that
/// visit is over. When nobody has worked here so far, the one who came last.
pub fn receiver(visits: &[i32], at_work: Option<i32>) -> Option<i32> {
    match at_work {
        Some(visit) => visits.iter().copied().find(|v| *v == visit),
        None => visits.iter().copied().max(),
    }
}

/// The number of pages of a document that Windows' driver has written.
pub fn pages(pdf: &[u8]) -> usize {
    let mut rest = pdf;
    let mut count = 0;
    while let Some(at) = rest.iter().position(|b| *b == b'/') {
        rest = &rest[at + 1..];
        if let Some(kind) = rest.strip_prefix(b"Type") {
            let spaces = kind.iter().take_while(|b| b.is_ascii_whitespace()).count();
            if let Some(after) = kind[spaces..].strip_prefix(b"/Page") {
                if !after.first().map_or(false, u8::is_ascii_alphanumeric) {
                    count += 1;
                }
            }
        }
    }
    count
}

/// A document whose printing was stopped in the middle has no end.
pub fn is_whole(pdf: &[u8]) -> bool {
    let end = &pdf[pdf.len().saturating_sub(1024)..];
    pdf.starts_with(b"%PDF-") && end.windows(5).any(|w| w == b"%%EOF")
}

/// The number of pages goes along at the end of the name of a job, for the question on the
/// other side and for the list of the panel.
pub fn pages_in(job: &str) -> usize {
    job.rsplit('/')
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_gets_the_document() {
        allow(vec![7]);
        assert!(may(7) && !may(8));
        assert_eq!(at_work(), None);
        worked(101);
        assert_eq!(at_work(), Some(101));
        std::thread::sleep(std::time::Duration::from_millis(5));
        worked(102);
        assert_eq!(at_work(), Some(102));
        std::thread::sleep(std::time::Duration::from_millis(5));
        worked(101);
        assert_eq!(at_work(), Some(101));
        ended(101);
        assert_eq!(at_work(), Some(102));
        ended(7);
        assert!(!may(7));

        assert_eq!(receiver(&[], None), None);
        assert_eq!(receiver(&[101, 103, 102], None), Some(103));
        assert_eq!(receiver(&[101, 103, 102], Some(101)), Some(101));
        assert_eq!(receiver(&[103, 102], Some(101)), None);
    }

    #[test]
    fn counting() {
        let two = b"%PDF-1.7\n<< /Type /Pages /Count 2 >> << /Rotate 0 /Type /Page >> <</Type/Page/A 1>>\n%%EOF\n";
        assert_eq!(pages(two), 2);
        assert!(is_whole(two));
        assert!(!is_whole(&two[..two.len() - 8]));
        assert!(!is_whole(b""));
        assert_eq!(pages(b""), 0);
        assert_eq!(pages(b"/Type /PageLabel /Type"), 0);
        assert_eq!(pages_in("x://FsJob//Printer/1767139200123/12"), 12);
        assert_eq!(pages_in("x"), 0);
    }
}
