//! Reads what Windows has written down: command lines, shortcuts, tasks and a part of its event
//! log. Nothing here asks Windows for anything, so the tests run everywhere.

/// What can start, by the end of its name.
const PROGRAMS: &[&str] = &[".exe", ".com", ".bat", ".cmd", ".msi"];

/// Everybody can write into some of the lists that are read here, and that must not keep this app
/// busy. So this is the most of a line, of the programs in it, and of the paths in a shortcut.
const MOST_LETTERS: usize = 4096;
const MOST_PROGRAMS: usize = 20;
const MOST_PATHS: usize = 200;
/// Windows itself allows no more in one task.
const MOST_COMMANDS: usize = 32;

/// The entries of one of Windows' lists, without those that cannot be read. A broken list can answer
/// with an error for ever, so a hundred in a row are its end.
pub fn good<T, E>(list: impl Iterator<Item = Result<T, E>>) -> impl Iterator<Item = T> {
    let mut bad = 0;
    list.take_while(move |one| {
        bad = if one.is_ok() { 0 } else { bad + 1 };
        bad < 100
    })
    .flatten()
}

/// The last part of a path.
pub fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// The places right after the names of programs in the text, in their order. A name counts only when
/// it ends there, so `setup.exe.log` is none.
fn ends_of_programs(text: &str) -> Vec<usize> {
    let small = text.to_ascii_lowercase();
    let mut ends: Vec<usize> = PROGRAMS
        .iter()
        .flat_map(|ending| small.match_indices(ending).map(|(at, _)| at + ending.len()))
        .filter(|end| {
            let next = text.get(*end..).and_then(|rest| rest.chars().next());
            next.map_or(true, |c| c.is_whitespace() || matches!(c, ',' | '"' | '\'' | ';' | ')'))
        })
        .collect();
    ends.sort_unstable();
    ends
}

/// Where the last path with a drive begins, such as `C:\`.
fn start_of_path(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    (0..bytes.len().saturating_sub(2)).rev().find(|at| {
        bytes[*at].is_ascii_alphabetic()
            && bytes[at + 1] == b':'
            && matches!(bytes[at + 2], b'\\' | b'/')
    })
}

/// The programs in a command line, in their order. Most of these lines have their quotes in the
/// wrong place or none at all, so this looks for the names of programs instead.
pub fn programs_in(command: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let end = command.char_indices().nth(MOST_LETTERS).map_or(command.len(), |(at, _)| at);
    for part in command.get(..end).unwrap_or_default().split('"') {
        let mut start = 0;
        for end in ends_of_programs(part) {
            let one = part.get(start..end).unwrap_or_default();
            start = end;
            let one = start_of_path(one).and_then(|at| one.get(at..)).unwrap_or(one);
            let one = one.trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '\''));
            if found.len() < MOST_PROGRAMS && !one.is_empty() && !found.iter().any(|known| known == one)
            {
                found.push(one.to_owned());
            }
        }
    }
    found
}

/// Puts in the folders of a person, whose home is `home`. Windows would put in those of this app.
pub fn at_home(text: &str, home: &str) -> String {
    let folder = |name: &str| match name.to_ascii_lowercase().as_str() {
        "userprofile" => Some(""),
        "appdata" => Some(r"\AppData\Roaming"),
        "localappdata" => Some(r"\AppData\Local"),
        "temp" | "tmp" => Some(r"\AppData\Local\Temp"),
        _ => None,
    };
    let mut whole = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('%').filter(|_| !home.is_empty()) {
        whole.push_str(before);
        match after.split_once('%').and_then(|(name, next)| Some((folder(name)?, next))) {
            Some((folder, next)) => {
                whole.push_str(home);
                whole.push_str(folder);
                rest = next;
            }
            None => {
                whole.push('%');
                rest = after;
            }
        }
    }
    whole + rest
}

/// True for a program that is about to remove a tool. `name` is the name of its file, `command` the
/// whole line that started it.
pub fn is_remover(name: &str, command: &str) -> bool {
    let name = name.to_lowercase();
    // The last two are copies that some of them make of themselves.
    if name.contains("unins") || ["un_a.exe", "au_.exe"].contains(&name.as_str()) {
        return true;
    }
    command.split_whitespace().skip(1).any(|word| {
        let word = word.to_lowercase();
        ["--uninstall", "--remove", "-uninstall", "/uninstall"].contains(&word.as_str())
            // Also a copy of itself, with an odd name.
            || word.starts_with("/secondphase=")
    })
}

/// The programs in a shortcut. It has their paths as plain text, in one or in two bytes a letter.
pub fn programs_in_shortcut(bytes: &[u8]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut paths = 0;
    for wide in [false, true] {
        let step = if wide { 2 } else { 1 };
        let letter = |at: usize| -> Option<u16> {
            let low = *bytes.get(at)? as u16;
            let high = if wide { *bytes.get(at + 1)? as u16 } else { 0 };
            Some(low | high << 8)
        };
        let is = |at: usize, wanted: u8| letter(at) == Some(wanted as u16);
        for at in 0..bytes.len() {
            let drive = letter(at).and_then(|c| u8::try_from(c).ok());
            if !drive.map_or(false, |c| c.is_ascii_alphabetic())
                || !is(at + step, b':')
                || !is(at + 2 * step, b'\\')
            {
                continue;
            }
            paths += 1;
            if paths > MOST_PATHS || found.len() >= MOST_PROGRAMS {
                return found;
            }
            let letters = (at..).step_by(step).map_while(letter);
            let path: Vec<u16> = letters.take_while(|c| *c >= 0x20).take(1000).collect();
            for one in programs_in(&String::from_utf16_lossy(&path)) {
                if !found.contains(&one) {
                    found.push(one);
                }
            }
        }
    }
    found
}

/// Text from Windows: two bytes a letter with a mark in front, or UTF-8.
pub fn text_of(bytes: &[u8]) -> String {
    match bytes {
        [0xff, 0xfe, rest @ ..] => {
            let letters: Vec<u16> = rest
                .chunks_exact(2)
                .map(|two| u16::from_le_bytes([two[0], two[1]]))
                .collect();
            String::from_utf16_lossy(&letters)
        }
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// What stands in each `<name …>` of such a text.
fn inside<'a>(text: &'a str, name: &'a str) -> impl Iterator<Item = &'a str> + 'a {
    let mut rest = text;
    std::iter::from_fn(move || loop {
        let at = rest.find('<')?;
        rest = rest.get(at + 1..)?;
        let Some(after) = rest.strip_prefix(name) else {
            continue;
        };
        if !after.starts_with(|c: char| c == '>' || c.is_whitespace()) {
            continue;
        }
        let (head, body) = after.split_once('>')?;
        if head.ends_with('/') {
            continue;
        }
        let end = body.find(&format!("</{name}>"))?;
        let (one, after) = body.split_at(end);
        rest = after;
        return Some(one);
    })
}

fn plain(text: &str) -> String {
    text.trim()
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// One of Windows' planned tasks.
#[derive(Debug, PartialEq)]
pub struct Task {
    pub on: bool,
    /// For whom it starts something: mostly a number, as in the registry.
    pub user: String,
    /// What it starts.
    pub commands: Vec<String>,
}

pub fn task_in(text: &str) -> Task {
    let first = |text: &str, name: &str| inside(text, name).next().map(plain);
    Task {
        on: inside(text, "Settings").all(|settings| {
            first(settings, "Enabled").map_or(true, |on| !on.eq_ignore_ascii_case("false"))
        }),
        user: inside(text, "Principal")
            .find_map(|principal| first(principal, "UserId"))
            .unwrap_or_default(),
        commands: inside(text, "Exec")
            .take(MOST_COMMANDS)
            .map(|one| {
                let command = first(one, "Command").unwrap_or_default();
                let words = first(one, "Arguments").unwrap_or_default();
                // Quotes end a path with spaces. The task itself needs none there.
                format!("\"{}\" {words}", command.trim_matches('"'))
            })
            .collect(),
    }
}

/// When somebody came in from another computer for the last time, from Windows' own log of its
/// remote desktop. Sign-ins at the computer itself are in the same log, as `LOCAL`.
pub fn last_visit_in(log: &str) -> Option<i64> {
    log.split("<Event ")
        .filter(|event| {
            inside(event, "Address").map(plain).any(|from| {
                !from.is_empty() && !from.eq_ignore_ascii_case("local") && from != "::1"
            })
        })
        .filter_map(|event| {
            let (_, after) = event.split_once("SystemTime=")?;
            let sign = after.chars().next()?;
            let time = after.get(1..)?.split(sign).next()?;
            Some(chrono::DateTime::parse_from_rfc3339(time).ok()?.timestamp())
        })
        .max()
}

/// Windows notes here whether a program may start with it: 12 bytes, and an odd first one means
/// that it was switched off. Without a note it may start.
pub fn may_start(note: &[u8]) -> bool {
    note.first().map_or(true, |first| first % 2 == 0)
}

/// The note for "switched off". The time is in Windows' own counting.
pub fn switched_off(time: u64) -> Vec<u8> {
    let mut note = vec![3, 0, 0, 0];
    note.extend_from_slice(&time.to_le_bytes());
    note
}

pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn from_hex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(text.get(at..at + 2)?, 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soni_tools_read_programs_from_a_command_line() {
        for (command, programs) in [
            (r#""C:\Program Files (x86)\AnyDesk\AnyDesk.exe" --service"#, vec![r"C:\Program Files (x86)\AnyDesk\AnyDesk.exe"]),
            (r"C:\Program Files\Some Tool\tool.exe -run -a", vec![r"C:\Program Files\Some Tool\tool.exe"]),
            (r"C:\Program Files\TeamViewer\TeamViewer.EXE", vec![r"C:\Program Files\TeamViewer\TeamViewer.EXE"]),
            (r"C:\Program Files\Some Tool\tool.exe,0", vec![r"C:\Program Files\Some Tool\tool.exe"]),
            (r"\??\C:\Windows\system32\some.exe", vec![r"C:\Windows\system32\some.exe"]),
            (r#"cmd.exe /c start "" "D:\a b\AnyDesk.exe" --tray"#, vec!["cmd.exe", r"D:\a b\AnyDesk.exe"]),
            (r"cmd /c start C:\x\AnyDesk.exe", vec![r"C:\x\AnyDesk.exe"]),
            (r"C:\one.exe C:\two.exe", vec![r"C:\one.exe", r"C:\two.exe"]),
            (r"MsiExec.exe /X{C4B2A8E1-0000}", vec!["MsiExec.exe"]),
            (r#"rundll32.exe "C:\x\some.dll",Start"#, vec!["rundll32.exe"]),
            (r"C:\x\setup.exe.log", vec![]),
            (r"C:\x\some.exert", vec![]),
            (r"C:\команда\é.exe -x", vec![r"C:\команда\é.exe"]),
            ("", vec![]),
            ("\"", vec![]),
            (".exe", vec![".exe"]),
            (" , ", vec![]),
            (r"C:\", vec![]),
            ("é:\\x.exe", vec!["é:\\x.exe"]),
            (r"C:\a.exe.com C:\b.exe;C:\a.exe.com", vec![r"C:\a.exe.com", r"C:\b.exe"]),
        ] {
            assert_eq!(programs_in(command), programs, "{command}");
        }
        assert_eq!(file_name(r"C:\a b\c.exe"), "c.exe");
        assert_eq!(file_name("c.exe"), "c.exe");
        assert_eq!(file_name(r"C:\"), "");
    }

    #[test]
    fn soni_tools_let_a_tool_be_removed() {
        for (name, command) in [
            ("AnyDesk.exe", r#""C:\Program Files (x86)\AnyDesk\AnyDesk.exe" --uninstall"#),
            ("AnyDesk.exe", r"AnyDesk.exe --silent --Remove"),
            ("uninstall.exe", ""),
            ("unins000.exe", r#""C:\Program Files\x\unins000.exe" /SILENT"#),
            ("Un_A.exe", r"C:\Temp\~nsuA.tmp\Un_A.exe"),
            ("_iu14D2N.tmp", r#""C:\Temp\_iu14D2N.tmp" /SECONDPHASE="C:\x\unins000.exe" /SILENT"#),
        ] {
            assert!(is_remover(name, command), "{name} {command}");
        }
        for (name, command) in [
            ("AnyDesk.exe", r#""C:\Program Files (x86)\AnyDesk\AnyDesk.exe" --service"#),
            ("AnyDesk.exe", "--uninstall"),
            ("AnyDesk.exe", ""),
            ("TeamViewer.exe", r"C:\remove\TeamViewer.exe"),
        ] {
            assert!(!is_remover(name, command), "{name} {command}");
        }
    }

    #[test]
    fn soni_tools_read_the_folders_of_a_person() {
        let home = r"C:\Users\é";
        for (text, whole) in [
            (r"%LOCALAPPDATA%\a\b.exe -x", r"C:\Users\é\AppData\Local\a\b.exe -x"),
            (r#""%AppData%\a.exe" "%Temp%\b""#, r#""C:\Users\é\AppData\Roaming\a.exe" "C:\Users\é\AppData\Local\Temp\b""#),
            (r"%UserProfile%\a.exe", r"C:\Users\é\a.exe"),
            (r"%windir%\a.exe %appdata%", r"%windir%\a.exe C:\Users\é\AppData\Roaming"),
            ("100%appdata%", r"100C:\Users\é\AppData\Roaming"),
            ("50% of %tmp", "50% of %tmp"),
            ("%%", "%%"),
            ("", ""),
        ] {
            assert_eq!(at_home(text, home), whole);
            assert_eq!(at_home(text, ""), text);
        }
    }

    fn wide(text: &str) -> Vec<u8> {
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn soni_tools_read_programs_from_a_shortcut() {
        // Parts of a real one: the head, the target in one byte a letter, then texts in two.
        let mut bytes = vec![0x4c, 0, 0, 0, 1, 0x14, 2, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0];
        bytes.extend_from_slice(b"\0\x1f\0C:\\Program Files (x86)\\AnyDesk\\AnyDesk.exe\0\0");
        bytes.extend(wide(r"..\AnyDesk.exe"));
        bytes.extend_from_slice(&[0x23, 0]);
        bytes.extend(wide(r"C:\Program Files (x86)\AnyDesk"));
        assert_eq!(programs_in_shortcut(&bytes), vec![r"C:\Program Files (x86)\AnyDesk\AnyDesk.exe"]);
        // Only in two bytes, and at an odd place.
        let mut bytes = vec![7];
        bytes.extend(wide("C:\\команда\\some tool.exe\0"));
        assert_eq!(programs_in_shortcut(&bytes), vec![r"C:\команда\some tool.exe"]);
        for odd in [&b""[..], b"C", b"C:", b"C:\\", b"C\0:\0\\", b"C:\\x.exe", &[0xff; 300]] {
            assert!(programs_in_shortcut(odd).len() <= 1);
        }
    }

    const TASK: &str = r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><LogonTrigger><Enabled>true</Enabled></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>S-1-5-21-7</UserId></Principal></Principals>
  <Settings><Hidden>false</Hidden><Enabled>false</Enabled></Settings>
  <Actions Context="Author">
    <Exec><Command>C:\Some Tool\tool.exe</Command><Arguments>-a &quot;b &amp; c&quot;</Arguments></Exec>
    <ComHandler><ClassId>{x}</ClassId></ComHandler>
    <Exec><Command>"C:\other.exe"</Command></Exec>
  </Actions>
</Task>"#;

    #[test]
    fn soni_tools_read_a_task() {
        let task = task_in(TASK);
        assert!(!task.on);
        assert_eq!(task.user, "S-1-5-21-7");
        assert_eq!(task.commands, vec![r#""C:\Some Tool\tool.exe" -a "b & c""#, r#""C:\other.exe" "#]);
        assert_eq!(programs_in(&task.commands[0]), vec![r"C:\Some Tool\tool.exe"]);
        // The line of a trigger says nothing about the whole task.
        let on = TASK.replace("<Hidden>false</Hidden><Enabled>false</Enabled>", "");
        assert!(task_in(&on.replace(">true<", ">false<")).on);
        let mut bytes = vec![0xff, 0xfe];
        bytes.extend(wide(TASK));
        assert_eq!(task_in(&text_of(&bytes)), task);
        bytes.push(0);
        assert_eq!(task_in(&text_of(&bytes)), task);
        for odd in ["", "<", "<Exec>", "<Exec><Command>", "<Exec/>", "<Exec", "</Exec>", "<<<>>>"] {
            assert_eq!(task_in(odd).commands.len(), 0, "{odd}");
        }
    }

    #[test]
    fn soni_tools_read_no_more_than_needed() {
        // A broken list answers with an error for ever.
        let broken = (0..).map(|n| if n < 3 { Ok(n) } else { Err(()) });
        assert_eq!(good(broken).collect::<Vec<i32>>(), [0, 1, 2]);
        let holes = (0..1000).map(|n| if n % 3 == 0 { Ok(n) } else { Err(()) });
        assert_eq!(good(holes).count(), 334);

        let many: String = (0..100).map(|n| format!("C:\\{n}.exe ")).collect();
        assert_eq!(programs_in(&many).len(), MOST_PROGRAMS);
        let same = format!("{}C:\\last.exe", ".exe ".repeat(800));
        assert_eq!(programs_in(&same), [".exe", r"C:\last.exe"]);
        assert_eq!(programs_in_shortcut(many.as_bytes()).len(), MOST_PROGRAMS);
        let late = format!("{}C:\\late.exe", "é ".repeat(MOST_LETTERS));
        assert!(programs_in(&late).is_empty());
        assert!(programs_in_shortcut("C:\\".repeat(80_000).as_bytes()).is_empty());
        let tasks = "<Exec><Command>a.exe</Command></Exec>".repeat(50);
        assert_eq!(task_in(&tasks).commands.len(), MOST_COMMANDS);
    }

    #[test]
    fn soni_tools_read_the_last_visit() {
        let event = |time: &str, from: &str| {
            format!(
                "<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System>\
                 <EventID>21</EventID><TimeCreated SystemTime='{time}'/></System><UserData>\
                 <EventXML xmlns=\"Event_NS\"><User>PC\\Somebody</User><SessionID>2</SessionID>\
                 <Address>{from}</Address></EventXML></UserData></Event>"
            )
        };
        let old = event("2026-12-30T14:23:11.1234567Z", "192.168.1.20");
        let here = event("2026-12-31T08:00:00.0000000Z", "LOCAL");
        let none = event("2026-12-31T09:00:00.0000000Z", "");
        assert_eq!(last_visit_in(&format!("{here}\r\n{none}{old}")), Some(1_798_640_591));
        assert_eq!(last_visit_in(&here), None);
        assert_eq!(last_visit_in(""), None);
        assert_eq!(last_visit_in(&old.replace("2026-12-30T", "")), None);
    }

    #[test]
    fn soni_tools_read_what_may_start() {
        assert!(may_start(&[]));
        assert!(may_start(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
        assert!(may_start(&[6, 0, 0, 0]));
        assert!(!may_start(&[3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]));
        let off = switched_off(0x0102_0304_0506_0708);
        assert_eq!(off, vec![3, 0, 0, 0, 8, 7, 6, 5, 4, 3, 2, 1]);
        assert!(!may_start(&off));
        assert_eq!(from_hex(&to_hex(&off)), Some(off));
        assert_eq!(from_hex(""), Some(vec![]));
        for odd in ["0", "0g", "é", "+1"] {
            assert_eq!(from_hex(odd), None, "{odd}");
        }
    }
}
