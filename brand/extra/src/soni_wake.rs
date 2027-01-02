//! Waking a sleeping computer from outside.
//!
//! The signal works only inside one network, so a computer that is on in the same place sends
//! it. It carries nothing but the number of the sleeping computer's network card. This file also
//! tells the console whether this computer is ready to be woken, and if not, why.

use hbb_common::{bail, log, ResultType};
use serde_json::{json, Value};
use std::{
    net::{Ipv4Addr, UdpSocket},
    sync::Mutex,
    time::{Duration, Instant},
};

/// Card, driver and power settings change seldom.
const LOOK_AGAIN: Duration = Duration::from_secs(600);
const MOST_CARDS: usize = 8;
const ROUNDS: usize = 3;

struct News {
    state: Option<(Instant, Value)>,
    /// The state that the console has. None while the console does not ask for it.
    there: Option<String>,
}

static NEWS: Mutex<News> = Mutex::new(News {
    state: None,
    there: None,
});

fn news_of() -> std::sync::MutexGuard<'static, News> {
    NEWS.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// What the console said: `{"have": "<sum of the state it knows>"}`, or nothing.
pub fn hear(word: Option<&Value>) {
    news_of().there = word.map(|w| w["have"].as_str().unwrap_or_default().to_owned());
}

/// The state of this computer, when the console has another one or none.
pub fn news() -> Option<Value> {
    let mut news = news_of();
    let there = news.there.clone()?;
    let fresh = news
        .state
        .as_ref()
        .map_or(false, |(at, _)| at.elapsed() < LOOK_AGAIN);
    if !fresh {
        news.state = Some((Instant::now(), state()));
    }
    let (_, state) = news.state.as_ref()?;
    (state["sum"].as_str() != Some(there.as_str())).then(|| state.clone())
}

struct Card {
    mac: String,
    ip: Ipv4Addr,
    length: u8,
    cable: bool,
    main: bool,
    #[cfg_attr(not(windows), allow(dead_code))]
    adapter: String,
    #[cfg_attr(not(windows), allow(dead_code))]
    description: String,
}

/// The network cards that are connected, the one to the internet first.
fn cards() -> Vec<Card> {
    const UP: u32 = 1;
    let all = default_net::get_interfaces();
    let mut found: Vec<Card> = Vec::new();
    for one in &all {
        let (Some(mac), Some(ip)) = (one.mac_addr.as_ref(), one.ipv4.first()) else {
            continue;
        };
        let mac = mac.address().to_uppercase();
        if one.flags & UP == 0 || ip.addr.is_loopback() || read_mac(&mac).is_none() {
            continue;
        }
        // On a computer that runs virtual ones, the address sits on a virtual switch. The real
        // card behind it has the same number.
        let real = all
            .iter()
            .find(|other| {
                other.index != one.index
                    && other.ipv4.is_empty()
                    && other
                        .mac_addr
                        .as_ref()
                        .map_or(false, |m| m.address().to_uppercase() == mac)
            })
            .unwrap_or(one);
        found.push(Card {
            mac,
            ip: ip.addr,
            length: ip.prefix_len,
            cable: !matches!(
                real.if_type,
                default_net::interface::InterfaceType::Wireless80211
            ),
            main: one.gateway.is_some(),
            adapter: real.name.clone(),
            description: real.description.clone().unwrap_or_default(),
        });
    }
    found.sort_by_key(|card| (!card.main, !card.cable));
    found.truncate(MOST_CARDS);
    found
}

fn state() -> Value {
    let cards = cards();
    let (ready, why) = ready(&cards);
    let mut state = json!({
        "cards": cards
            .iter()
            .map(|card| {
                json!({
                    "mac": card.mac,
                    "ip": card.ip.to_string(),
                    "len": card.length,
                    "cable": card.cable,
                    "main": card.main,
                })
            })
            .collect::<Vec<_>>(),
        "ready": ready,
        "why": why,
    });
    state["sum"] = json!(sum(&state.to_string()));
    state
}

/// A short mark of a text. Two texts with the same one are the same.
pub fn sum(text: &str) -> String {
    use sha2::{Digest, Sha256};
    let sum = Sha256::digest(text.as_bytes());
    sum.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// "yes", "no" or "unknown", and short words for the reasons:
///
/// - `virtual`: a virtual computer. Its host starts it.
/// - `no-cable`: connected without a cable.
/// - `no-sleep`: this computer has no sleep.
/// - `card`: Windows does not let the network card wake the computer.
/// - `magic`: the driver of the network card has the wake signal switched off.
/// - `fast-start`: only a remark. After "Shut down" the card does not listen.
///
/// The switch in the computer's start-up settings (BIOS) cannot be read from here.
fn ready(cards: &[Card]) -> (&'static str, Vec<&'static str>) {
    let mut why = Vec::new();
    if parts::is_virtual() {
        why.push("virtual");
        return ("no", why);
    }
    let Some(card) = cards.iter().find(|card| card.main).or(cards.first()) else {
        return ("unknown", why);
    };
    if !card.cable {
        why.push("no-cable");
    }
    if parts::can_sleep() == Some(false) {
        why.push("no-sleep");
    }
    let may = parts::may_wake(card);
    if may == Some(false) {
        why.push("card");
    }
    if parts::listens(card) == Some(false) {
        why.push("magic");
    }
    let ready = if !why.is_empty() {
        "no"
    } else if may.is_none() {
        "unknown"
    } else {
        "yes"
    };
    if parts::fast_start() {
        why.push("fast-start");
    }
    (ready, why)
}

/// Compares the names that two parts of Windows give to the same card. One of them may end with
/// a counter, such as "#2" or "(002)".
#[cfg_attr(not(windows), allow(dead_code))]
fn plain(name: &str) -> String {
    let name = name.trim().to_lowercase();
    let start = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == ')');
    match start.strip_suffix(|c| c == '(' || c == '#') {
        Some(rest) if rest.ends_with(' ') => rest.trim_end().to_owned(),
        _ => name.clone(),
    }
}

#[cfg(windows)]
mod parts {
    use super::{plain, Card};
    use windows::Win32::System::Power::{
        DevicePowerClose, DevicePowerEnumDevices, DevicePowerOpen, GetPwrCapabilities,
        SYSTEM_POWER_CAPABILITIES,
    };
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};

    const PRESENT: u32 = 0x2000_0000;
    const WAKE_ENABLED: u32 = 0x0800_0000;
    const NETWORK_CARDS: &str =
        r"SYSTEM\CurrentControlSet\Control\Class\{4d36e972-e325-11ce-bfc1-08002be10318}";

    fn text(key: &str, name: &str) -> String {
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(key)
            .and_then(|key| key.get_value::<String, _>(name))
            .unwrap_or_default()
    }

    pub fn is_virtual() -> bool {
        let bios = r"HARDWARE\DESCRIPTION\System\BIOS";
        let who = format!(
            "{} {}",
            text(bios, "SystemManufacturer"),
            text(bios, "SystemProductName")
        )
        .to_lowercase();
        [
            "virtual",
            "vmware",
            "qemu",
            "kvm",
            "xen",
            "parallels",
            "bochs",
        ]
        .iter()
        .any(|word| who.contains(word))
    }

    pub fn can_sleep() -> Option<bool> {
        let mut can = SYSTEM_POWER_CAPABILITIES::default();
        if !unsafe { GetPwrCapabilities(&mut can) } {
            return None;
        }
        Some(can.SystemS3 || can.AoAc || (can.SystemS4 && can.HiberFilePresent))
    }

    /// Whether Windows lets the card wake the computer.
    pub fn may_wake(card: &Card) -> Option<bool> {
        let wanted = plain(&card.description);
        let mut may = false;
        unsafe {
            if !DevicePowerOpen(None) {
                return None;
            }
            for index in 0..500 {
                let mut name = [0u16; 512];
                let mut size = std::mem::size_of_val(&name) as u32;
                let more = DevicePowerEnumDevices(
                    index,
                    PRESENT | WAKE_ENABLED,
                    0,
                    Some(name.as_mut_ptr() as *mut u8),
                    &mut size,
                );
                if !more {
                    break;
                }
                let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
                may |= plain(&String::from_utf16_lossy(&name[..end])) == wanted;
            }
            let _ = DevicePowerClose();
        }
        Some(may)
    }

    /// Whether the card's driver listens for the signal. None when it has no such setting.
    pub fn listens(card: &Card) -> Option<bool> {
        let all = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(NETWORK_CARDS)
            .ok()?;
        for name in all.enum_keys().flatten() {
            let Ok(key) = all.open_subkey(&name) else {
                continue;
            };
            let adapter: String = key.get_value("NetCfgInstanceId").unwrap_or_default();
            if adapter.eq_ignore_ascii_case(&card.adapter) {
                let on: String = key.get_value("*WakeOnMagicPacket").ok()?;
                return Some(on.trim() != "0");
            }
        }
        None
    }

    /// "Shut down" then only puts the computer into a deep sleep in which no card listens.
    pub fn fast_start() -> bool {
        let power = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(r"SYSTEM\CurrentControlSet\Control\Session Manager\Power");
        power
            .and_then(|key| key.get_value::<u32, _>("HiberbootEnabled"))
            .map_or(false, |on| on == 1)
    }
}

#[cfg(not(windows))]
mod parts {
    use super::Card;

    pub fn is_virtual() -> bool {
        false
    }

    pub fn can_sleep() -> Option<bool> {
        None
    }

    /// On a Mac this is one switch for the whole computer.
    pub fn may_wake(_card: &Card) -> Option<bool> {
        if !cfg!(target_os = "macos") {
            return None;
        }
        let said = std::process::Command::new("/usr/bin/pmset")
            .arg("-g")
            .output()
            .ok()?;
        let said = String::from_utf8_lossy(&said.stdout).to_string();
        let line = said.lines().find(|l| l.trim_start().starts_with("womp"))?;
        Some(line.trim_end().ends_with('1'))
    }

    pub fn listens(_card: &Card) -> Option<bool> {
        None
    }

    pub fn fast_start() -> bool {
        false
    }
}

/// The six numbers of a card. None for text that is not one, or for an empty one.
fn read_mac(text: &str) -> Option<[u8; 6]> {
    let mut mac = [0u8; 6];
    let mut parts = text.split(|c| c == ':' || c == '-');
    for one in mac.iter_mut() {
        let part = parts.next()?;
        if part.len() != 2 || !part.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        *one = u8::from_str_radix(part, 16).ok()?;
    }
    (parts.next().is_none() && mac != [0; 6]).then_some(mac)
}

fn signal(mac: &[u8; 6]) -> Vec<u8> {
    let mut text = vec![0xff; 6];
    for _ in 0..16 {
        text.extend_from_slice(mac);
    }
    text
}

/// The address that reaches everybody in this network.
fn everybody(ip: Ipv4Addr, length: u8) -> Ipv4Addr {
    let others = u32::MAX.checked_shr(length as u32).unwrap_or(0);
    Ipv4Addr::from(u32::from(ip) | others)
}

/// Sends the wake signal for the given cards into every network of this computer.
pub fn send(data: &Value) -> ResultType<String> {
    let macs: Vec<[u8; 6]> = data["macs"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|mac| read_mac(mac.as_str()?))
                .take(MOST_CARDS)
                .collect()
        })
        .unwrap_or_default();
    if macs.is_empty() {
        bail!("no-card");
    }
    let networks: Vec<_> = cards().iter().map(|c| (c.ip, c.length)).collect();
    let mut reached = 0;
    for round in 0..ROUNDS {
        if round > 0 {
            std::thread::sleep(Duration::from_millis(700));
        }
        reached = 0;
        for (ip, length) in &networks {
            match send_from(*ip, everybody(*ip, *length), &macs) {
                Ok(()) => reached += 1,
                Err(err) => log::warn!("No wake signal over {ip}: {err}"),
            }
        }
    }
    if reached == 0 {
        bail!("no-network");
    }
    log::info!("Wake signal sent into {reached} networks");
    Ok(reached.to_string())
}

fn send_from(ip: Ipv4Addr, everybody: Ipv4Addr, macs: &[[u8; 6]]) -> std::io::Result<()> {
    let socket = UdpSocket::bind((ip, 0))?;
    socket.set_broadcast(true)?;
    for mac in macs {
        let signal = signal(mac);
        // Port 9 is the usual one, some cards listen on 7.
        socket.send_to(&signal, (Ipv4Addr::BROADCAST, 9))?;
        socket.send_to(&signal, (everybody, 9))?;
        socket.send_to(&signal, (everybody, 7))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soni_wake_signal_has_the_card_sixteen_times() {
        let mac = read_mac("00:1a:2B-3c:4d:5e").unwrap_or_default();
        assert_eq!(mac, [0, 0x1a, 0x2b, 0x3c, 0x4d, 0x5e]);
        let text = signal(&mac);
        assert_eq!(text.len(), 102);
        assert_eq!(&text[..6], &[0xff; 6]);
        assert!(text[6..].chunks(6).all(|part| part == mac));
    }

    #[test]
    fn soni_wake_refuses_what_is_no_card() {
        for wrong in [
            "",
            "00:00:00:00:00:00",
            "00:11:22:33:44",
            "00:11:22:33:44:55:66",
            "0:1:2:3:4:5",
            "zz:11:22:33:44:55",
            "+1:11:22:33:44:55",
        ] {
            assert_eq!(read_mac(wrong), None, "{wrong}");
        }
        assert!(send(&json!({"macs": ["nothing"]})).is_err());
        assert!(send(&Value::Null).is_err());
    }

    #[test]
    fn soni_wake_knows_the_address_for_everybody() {
        let ip = Ipv4Addr::new(192, 168, 7, 20);
        assert_eq!(everybody(ip, 24), Ipv4Addr::new(192, 168, 7, 255));
        assert_eq!(everybody(ip, 20), Ipv4Addr::new(192, 168, 15, 255));
        assert_eq!(everybody(ip, 32), ip);
        assert_eq!(everybody(ip, 0), Ipv4Addr::BROADCAST);
    }

    #[test]
    fn soni_wake_compares_names_without_their_counters() {
        let card = plain("Realtek PCIe GbE Family Controller");
        assert_eq!(plain("Realtek PCIe GbE Family Controller #2"), card);
        assert_eq!(plain("Realtek PCIe GbE Family Controller (002)"), card);
        assert_ne!(plain("Realtek PCIe 2.5GbE Family Controller"), card);
        assert_eq!(plain("Intel(R) Ethernet Connection I217-LM"), {
            plain("Intel(R) Ethernet Connection I217-LM #3")
        });
        assert_ne!(plain("Intel(R) I210"), plain("Intel(R) I211"));
    }

    #[test]
    fn soni_wake_tells_only_what_is_new() {
        hear(None);
        assert_eq!(news(), None);
        hear(Some(&json!({"have": ""})));
        let state = news().unwrap_or_default();
        assert!(state["cards"].is_array());
        assert_eq!(state["sum"].as_str().map(|s| s.len()), Some(16));
        hear(Some(&json!({ "have": state["sum"] })));
        assert_eq!(news(), None);
    }
}
