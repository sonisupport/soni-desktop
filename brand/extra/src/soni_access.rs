//! The access code of this computer, and how the app gets the one of another computer.
//!
//! The Soni Desktop panel opens a computer with it for administrators and for
//! the people they allow, so that nobody has to read out a password. The code
//! works next to the passwords that are shown and set on this computer.
//!
//! It is not stored here. It is worked out from the secret key that every
//! computer makes for itself, so it stays the same after a restart and an
//! update. The panel can ask for a new code: it sends a new round, and the code
//! of the last round stops working.

use hbb_common::{
    config::{Config, LocalConfig},
    log, timeout,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const OPTION_ROUND: &str = "soni-access-round";
const PURPOSE: &[u8] = b"soni-desktop access code\0";
const LENGTH: usize = 12;
// Without l, o, 0 and 1, because a person may have to type it.
const SIGNS: &[u8; 32] = b"23456789abcdefghijkmnpqrstuvwxyz";
// In milliseconds. Somebody waits for it, and then gets the password box.
const PANEL_TIMEOUT: u64 = 5_000;

pub fn code() -> Option<String> {
    make(&Config::get_key_pair().0, &Config::get_option(OPTION_ROUND))
}

/// With this the panel sees that it knows the right code. It does not give the code away.
pub fn check() -> Option<String> {
    code().map(|code| check_of(&Config::get_id(), &code))
}

/// Returns true when the code of this computer is a new one now.
pub fn set_round(round: &str) -> bool {
    if !is_round(round) || Config::get_option(OPTION_ROUND) == round {
        return false;
    }
    Config::set_option(OPTION_ROUND.to_owned(), round.to_owned());
    true
}

/// What opens the computer `id` in place of a typed password. The panel answers when
/// somebody is signed in to this app, and only for the computers this person may use.
pub async fn from_panel(id: &str, salt: &str) -> Option<Vec<u8>> {
    let token = LocalConfig::get_option("access_token");
    let server = crate::ui_interface::get_api_server();
    if token.is_empty() || server.is_empty() || salt.is_empty() {
        return None;
    }
    let body = json!({ "id": id, "salt": salt }).to_string();
    let header = format!("Authorization: Bearer {token}");
    let request = crate::post_request(format!("{server}/api/access-code"), body, &header);
    match timeout(PANEL_TIMEOUT, request).await {
        Ok(Ok(answer)) => read_answer(&answer),
        Ok(Err(err)) => {
            log::warn!("The panel could not be asked for the access code: {err}");
            None
        }
        Err(_) => {
            log::warn!("The panel took too long to answer for the access code");
            None
        }
    }
}

fn read_answer(answer: &str) -> Option<Vec<u8>> {
    let answer: Value = serde_json::from_str(answer).ok()?;
    let hash = hex::decode(answer.get("hash")?.as_str()?).ok()?;
    (hash.len() == 32).then_some(hash)
}

fn is_round(round: &str) -> bool {
    (1..=64).contains(&round.len()) && round.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn make(secret: &[u8], round: &str) -> Option<String> {
    if secret.is_empty() {
        return None;
    }
    let mut hasher = Sha256::new();
    hasher.update(PURPOSE);
    hasher.update(secret);
    hasher.update(round.as_bytes());
    Some(
        hasher
            .finalize()
            .iter()
            .take(LENGTH)
            .map(|byte| char::from(SIGNS[usize::from(byte % 32)]))
            .collect(),
    )
}

fn check_of(id: &str, code: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(id.as_bytes());
    hasher.update(b"\0");
    hasher.update(code.as_bytes());
    hasher
        .finalize()
        .iter()
        .take(4)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{check_of, is_round, make, read_answer, LENGTH, SIGNS};

    #[test]
    fn the_code_stays_the_same_until_a_new_round() {
        let first = make(b"secret key", "");
        assert_eq!(first, make(b"secret key", ""));
        assert_ne!(first, make(b"secret key", "r1"));
        assert_ne!(first, make(b"other key", ""));
        assert_ne!(make(b"secret key", "r1"), make(b"secret key", "r2"));
    }

    #[test]
    fn the_code_is_easy_to_type() {
        for round in ["", "a", "b", "c", "d"] {
            let code = make(b"secret key", round).unwrap_or_default();
            assert_eq!(code.len(), LENGTH);
            assert!(code.bytes().all(|b| SIGNS.contains(&b)));
        }
    }

    #[test]
    fn no_key_means_no_code() {
        assert_eq!(make(b"", "r1"), None);
    }

    #[test]
    fn only_plain_rounds_are_taken() {
        assert!(is_round("Ab9"));
        assert!(is_round(&"x".repeat(64)));
        for round in ["", "a b", "a-b", "\u{e4}", &"x".repeat(65)] {
            assert!(!is_round(round));
        }
    }

    // The panel works out the same value: hash('sha256', $id."\0".$code), 8 signs.
    #[test]
    fn the_check_value_is_the_one_of_the_panel() {
        assert_eq!(check_of("123456789", "abcdefgh2345"), "aa67f353");
    }

    #[test]
    fn only_a_whole_hash_is_taken_from_the_panel() {
        let good = format!(r#"{{"hash":"{}"}}"#, "0a".repeat(32));
        assert_eq!(read_answer(&good), Some(vec![10; 32]));
        for answer in [
            "",
            "[]",
            "Page not found",
            r#"{"error":"No access code for this computer"}"#,
            r#"{"hash":null}"#,
            r#"{"hash":""}"#,
            r#"{"hash":"0a0a"}"#,
            r#"{"hash":"zz"}"#,
        ] {
            assert_eq!(read_answer(answer), None, "{answer}");
        }
    }
}
