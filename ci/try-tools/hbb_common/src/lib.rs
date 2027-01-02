//! Only so much of it as the search for remote access tools needs.
pub use anyhow::{self, bail};
pub type ResultType<T> = anyhow::Result<T>;

pub fn say(kind: &str, text: std::fmt::Arguments) {
    println!("{kind} {text}");
}
#[macro_export]
macro_rules! soni_info { ($($t:tt)*) => { $crate::say("INFO", format_args!($($t)*)) } }
#[macro_export]
macro_rules! soni_warn { ($($t:tt)*) => { $crate::say("WARN", format_args!($($t)*)) } }
#[macro_export]
macro_rules! soni_error { ($($t:tt)*) => { $crate::say("ERROR", format_args!($($t)*)) } }
pub mod log {
    pub use crate::{soni_error as error, soni_info as info, soni_warn as warn};
}

pub fn get_time() -> i64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map(|d| d.as_millis()).unwrap_or(0) as _
}
