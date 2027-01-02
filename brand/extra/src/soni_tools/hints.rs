//! Other programs that are worth a look. They are in no list, and nothing happens to them: the
//! administrators only hear about them.
//!
//! - Programs without a valid signature that somebody has started from a download folder, from
//!   among the temporary files, or from a USB stick. check.rs looks at the signature.
//! - Programs that use a port which is typical for remote access tools.
//!
//! Everything else that runs on a computer is nobody's business, and stays there.

use std::{collections::HashSet, ops::RangeInclusive};

/// The ports on which the well-known tools wait, or reach the computers of their makers. Ports
/// that many other programs use, too, are left out.
const USUAL_PORTS: &[RangeInclusive<u16>] = &[
    1970..=1970,   // Netop
    3389..=3389,   // Windows Remote Desktop
    4899..=4899,   // Radmin
    5405..=5405,   // NetSupport
    5631..=5631,   // pcAnywhere
    5650..=5650,   // Remote Utilities
    5655..=5655,   // Remote Utilities, by way of its maker
    5900..=5909,   // VNC
    5938..=5938,   // TeamViewer
    6129..=6129,   // DameWare
    6568..=6568,   // AnyDesk
    6783..=6783,   // Splashtop
    7070..=7070,   // AnyDesk, without its maker in between
    8041..=8041,   // ScreenConnect
    21115..=21119, // the program that this app is built on
];

/// A program that the administrators should hear about.
#[derive(Debug, Clone, PartialEq)]
pub struct Hint {
    /// `unsigned`, `listens` or `talks`.
    pub what: &'static str,
    pub name: String,
    pub place: String,
    pub port: u16,
}

impl Hint {
    /// The same for everything that is the same news.
    pub fn key(&self) -> String {
        let place = if self.place.is_empty() { &self.name } else { &self.place };
        format!("{} {} {}", self.what, self.port, place.to_lowercase())
    }
}

/// Where programs lie that nobody has installed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    /// A download folder, a USB stick or a CD. Somebody has put the program there.
    Brought,
    /// Temporary files, and what a browser keeps for itself. Installers unpack their helpers here.
    Passing,
}

/// None for every other place. Drives in the network do not count. `is_plugged_in` is asked about
/// a drive such as `e:\`.
pub fn place_of(path: &str, is_plugged_in: impl Fn(&str) -> bool) -> Option<Place> {
    const PASSING: &[&str] = &[
        r"\appdata\local\temp\",
        r"\appdata\locallow\temp\",
        r"\windows\temp\",
        // Chrome, Edge and their relatives, Internet Explorer and Outlook, Firefox.
        r"\user data\",
        r"\inetcache\",
        r"\temporary internet files\",
        r"\mozilla\firefox\profiles\",
    ];
    let path = path.to_lowercase();
    let folder = path.get(..=path.rfind('\\')?)?;
    if PASSING.iter().any(|part| folder.contains(part)) {
        return Some(Place::Passing);
    }
    let drive = folder.get(..3).filter(|drive| drive.ends_with(r":\"));
    let is_brought = folder.contains(r"\downloads\") || drive.map_or(false, is_plugged_in);
    is_brought.then_some(Place::Brought)
}

/// True for the programs with which people open other programs.
pub fn is_by_hand(starter: &str) -> bool {
    const HANDS: &[&str] = &[
        "explorer",
        "cmd",
        "powershell",
        "pwsh",
        "wscript",
        "cscript",
        "mshta",
        // Browsers and mail.
        "chrome",
        "msedge",
        "firefox",
        "brave",
        "opera",
        "vivaldi",
        "iexplore",
        "outlook",
        "olk",
        "hxoutlook",
        "thunderbird",
        // Archives and documents.
        "winrar",
        "7zfm",
        "7zg",
        "winzip32",
        "winzip64",
        "bandizip",
        "peazip",
        "winword",
        "excel",
        "powerpnt",
        "acrobat",
        "acrord32",
    ];
    let name = starter.to_lowercase();
    HANDS.contains(&name.strip_suffix(".exe").unwrap_or(&name))
}

/// Whether a program from such a place counts. `starter` is the file name of the program that has
/// started it, and whether that one lies in such a place itself. It is None when it has ended.
pub fn counts(place: Place, starter: Option<(&str, bool)>) -> bool {
    match (place, starter) {
        (_, None) => true,
        // An installer has unpacked it. That one counts already.
        (_, Some((_, true))) => false,
        (Place::Brought, _) => true,
        (Place::Passing, Some((name, _))) => is_by_hand(name),
    }
}

/// A connection of this computer, or a port on which one of its programs waits for somebody.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pid: u32,
    waits: bool,
    /// The port on this computer, and the one on the other side.
    here: u16,
    there: u16,
    /// True when it does not leave this computer.
    inside: bool,
}

/// Reads Windows' list of connections as it lies in the memory: the number of lines, and then the
/// lines. `long` is the list with the long kind of addresses.
pub fn lines_in(table: &[u32], long: bool) -> Vec<Line> {
    const WAITS: u32 = 2;
    const CONNECTED: u32 = 5;
    /// Addresses and ports have their first byte first.
    fn is_inside(address: [u32; 4]) -> bool {
        let is_short = address[..3] == [0, 0, 0xffff_u32.to_be()];
        address == [0, 0, 0, 1_u32.to_be()] || (is_short && is_inside_short(address[3]))
    }
    fn is_inside_short(address: u32) -> bool {
        address.to_be() >> 24 == 127
    }
    let port = |word: u32| u16::from_be(word as u16);
    let Some((count, words)) = table.split_first() else {
        return Vec::new();
    };
    let lines = words.chunks_exact(if long { 14 } else { 6 }).take(*count as usize);
    lines
        .filter_map(|line| {
            let (state, pid, here, there, here_inside, there_inside) = match *line {
                [state, a, here, b, there, pid] => {
                    (state, pid, here, there, is_inside_short(a), is_inside_short(b))
                }
                [a, b, c, d, _, here, e, f, g, h, _, there, state, pid] => {
                    (state, pid, here, there, is_inside([a, b, c, d]), is_inside([e, f, g, h]))
                }
                _ => return None,
            };
            let waits = state == WAITS;
            (waits || state == CONNECTED).then(|| Line {
                pid,
                waits,
                here: port(here),
                there: port(there),
                inside: if waits { here_inside } else { there_inside },
            })
        })
        .collect()
}

/// Which programs use a typical port: the number of the program, what it does, and the port.
pub fn on_usual_ports(lines: &[Line]) -> Vec<(u32, &'static str, u16)> {
    let waiting: HashSet<u16> =
        lines.iter().filter(|line| line.waits).map(|line| line.here).collect();
    let mut found: Vec<_> = lines
        .iter()
        .filter(|line| !line.inside)
        .filter_map(|line| match line.waits {
            true => Some((line.pid, "listens", line.here)),
            // Somebody has come in from there. Then the port on the other side says nothing.
            false if waiting.contains(&line.here) => None,
            false => Some((line.pid, "talks", line.there)),
        })
        .filter(|(_, _, port)| USUAL_PORTS.iter().any(|ports| ports.contains(port)))
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soni_tools_places_of_downloads() {
        let place = |path: &str| place_of(path, |drive| drive == r"e:\");
        for path in [
            r"C:\Users\Somebody\Downloads\tool.exe",
            r"C:\Users\Somebody\downloads\new\tool (1).exe",
            r"D:\Downloads\tool.exe",
            r"E:\tool.exe",
            r"e:\folder\tool.exe",
        ] {
            assert_eq!(place(path), Some(Place::Brought), "{path}");
        }
        for path in [
            r"C:\Users\SOMEBO~1\AppData\Local\Temp\is-1.tmp\tool.exe",
            r"C:\Users\Somebody\AppData\Local\Temp\Temp1_tool.zip\tool.exe",
            r"C:\Windows\Temp\tool.exe",
            r"C:\Users\Somebody\AppData\Local\Microsoft\Edge\User Data\Default\tool.exe",
            r"C:\Users\Somebody\AppData\Local\Microsoft\Windows\INetCache\IE\AB\tool.exe",
            r"C:\Users\Somebody\AppData\Local\Mozilla\Firefox\Profiles\x\cache2\tool.exe",
        ] {
            assert_eq!(place(path), Some(Place::Passing), "{path}");
        }
        for path in [
            "",
            "tool.exe",
            r"C:\Program Files\Tool\tool.exe",
            r"C:\Users\Somebody\Desktop\tool.exe",
            r"C:\Users\Somebody\Desktop\downloads.exe",
            r"C:\Users\Somebody\AppData\Local\Zoom\Temporary\tool.exe",
            r"C:\Temperature\tool.exe",
            r"\\server\share\tool.exe",
            r"é:\tool.exe",
            r"\Device\HarddiskVolume3\tool.exe",
        ] {
            assert_eq!(place(path), None, "{path}");
        }
    }

    #[test]
    fn soni_tools_what_somebody_has_started() {
        for starter in ["explorer.exe", "EXPLORER.EXE", "chrome.exe", "cmd", "7zFM.exe"] {
            assert!(is_by_hand(starter), "{starter}");
        }
        for starter in ["", ".exe", "services.exe", "setup.exe", "explorer.exe.exe", "iexplorer.exe"] {
            assert!(!is_by_hand(starter), "{starter}");
        }
        assert!(counts(Place::Brought, Some(("explorer.exe", false))));
        assert!(counts(Place::Brought, Some(("something.exe", false))));
        assert!(counts(Place::Brought, None));
        assert!(!counts(Place::Brought, Some(("setup.exe", true))));
        assert!(counts(Place::Passing, Some(("explorer.exe", false))));
        assert!(counts(Place::Passing, None));
        // Programs unpack parts of themselves and start them.
        assert!(!counts(Place::Passing, Some(("something.exe", false))));
        assert!(!counts(Place::Passing, Some(("setup.exe", true))));
    }

    fn address(text: &str) -> Vec<u32> {
        let bytes = match text.parse().unwrap() {
            std::net::IpAddr::V4(short) => short.octets().to_vec(),
            std::net::IpAddr::V6(long) => long.octets().to_vec(),
        };
        bytes.chunks(4).map(|four| u32::from_le_bytes(four.try_into().unwrap())).collect()
    }

    /// As Windows has it in its memory.
    fn table(lines: &[(u32, &str, u16, &str, u16, u32)], long: bool) -> Vec<u32> {
        let port = |port: u16| vec![u32::from(port.to_be())];
        let mut table = vec![lines.len() as u32];
        for (state, here, here_port, there, there_port, pid) in lines {
            let (here, there) = (address(here), address(there));
            table.extend(match long {
                true => [here, vec![7], port(*here_port), there, vec![7], port(*there_port), vec![*state, *pid]],
                false => [vec![*state], here, port(*here_port), there, port(*there_port), vec![*pid], vec![]],
            }
            .concat());
        }
        table
    }

    #[test]
    fn soni_tools_connections() {
        let short = [
            (2, "0.0.0.0", 5900, "0.0.0.0", 0, 11),
            (2, "127.0.0.1", 5901, "0.0.0.0", 0, 12),
            (2, "0.0.0.0", 445, "0.0.0.0", 0, 4),
            (5, "192.168.1.9", 50000, "203.0.113.7", 5938, 13),
            (5, "192.168.1.9", 50001, "203.0.113.8", 5938, 13),
            (5, "127.0.0.1", 50002, "127.0.0.1", 5938, 14),
            (5, "192.168.1.9", 50003, "203.0.113.7", 443, 15),
            // Somebody came in to a file share, from a port that is only by chance one of these.
            (5, "192.168.1.9", 445, "192.168.1.10", 5900, 4),
            // Closed a moment ago.
            (11, "192.168.1.9", 50004, "203.0.113.7", 3389, 16),
        ];
        let found = on_usual_ports(&lines_in(&table(&short, false), false));
        assert_eq!(found, [(11, "listens", 5900), (13, "talks", 5938)]);

        let long = [
            (2, "::", 21118, "::", 0, 21),
            (2, "::1", 5900, "::", 0, 22),
            (5, "2001:db8::9", 50000, "2001:db8::7", 3389, 23),
            (5, "::1", 50001, "::1", 3389, 24),
            (5, "::ffff:127.0.0.1", 50002, "::ffff:127.0.0.1", 3389, 25),
            (5, "::ffff:192.168.1.9", 50003, "::ffff:203.0.113.7", 7070, 26),
        ];
        let found = on_usual_ports(&lines_in(&table(&long, true), true));
        assert_eq!(found, [(21, "listens", 21118), (23, "talks", 3389), (26, "talks", 7070)]);
    }

    #[test]
    fn soni_tools_odd_lists_of_connections() {
        let one = table(&[(2, "0.0.0.0", 5900, "0.0.0.0", 0, 11)], false);
        assert_eq!(lines_in(&[], false), []);
        assert_eq!(lines_in(&[0], true), []);
        // It says more or less than it has.
        assert_eq!(lines_in(&[9], false), []);
        assert_eq!(lines_in(&one[..6], false), []);
        assert_eq!(lines_in(&[&[u32::MAX], &one[1..]].concat(), false).len(), 1);
        assert_eq!(lines_in(&[&[0], &one[1..]].concat(), false).len(), 0);
        assert_eq!(lines_in(&one, true), []);
    }

    #[test]
    fn soni_tools_hints_with_the_same_news() {
        let hint = Hint {
            what: "talks",
            name: "Tool".to_owned(),
            place: r"C:\Tool\Tool.exe".to_owned(),
            port: 5900,
        };
        let same = Hint { place: r"c:\tool\TOOL.exe".to_owned(), name: "x".to_owned(), ..hint.clone() };
        assert_eq!(hint.key(), same.key());
        assert_ne!(hint.key(), Hint { port: 5901, ..hint.clone() }.key());
        assert_ne!(hint.key(), Hint { what: "listens", ..hint.clone() }.key());
        assert_ne!(hint.key(), Hint { place: String::new(), ..hint.clone() }.key());
    }
}
