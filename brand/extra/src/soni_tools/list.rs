//! The remote access tools that this app knows (list.txt), and how it recognizes one of them.
//!
//! The list is a part of the app. Administrators can add tools in the console, but only within
//! narrow limits (see `Added`). So neither a slip of the pen nor somebody who gets into the
//! console can use it to close the other programs on the computers.

use serde_derive::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Programs that only sound like a remote access tool. Somebody has to look at them, and they
/// can only be turned off after an administrator has added them to the list.
pub const OTHER: &str = "other";

/// The tools from the console have numbers: `own-1`, `own-2` and so on.
pub const ADDED: &str = "own-";

const MOST_PATTERNS: usize = 8;

const SOUNDS_LIKE_ONE: &[&str] = &[
    "*remote desktop*",
    "*remote access*",
    "*remote support*",
    "*remote control*",
    "*remote assist*",
    "citrix workspace*",
    "*horizon client*",
    "amazon workspaces*",
];

pub struct Tool {
    pub id: &'static str,
    /// Empty when the program says itself what it is called.
    pub name: &'static str,
    makers: Vec<&'static str>,
    products: Vec<&'static str>,
    files: Vec<&'static str>,
    services: Vec<&'static str>,
}

/// What is known about a program, a service, or a line in the list of installed programs.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Marks {
    /// Who signed the file, and who it says it is from.
    pub makers: Vec<String>,
    /// What it calls itself.
    pub products: Vec<String>,
    /// What the file is called now, and what its maker called it.
    pub files: Vec<String>,
    pub services: Vec<String>,
}

/// A program that was recognized.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Known {
    pub tool: String,
    pub name: String,
}

/// A tool that the administrators have added in the console.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Added {
    pub id: String,
    pub name: String,
    pub products: Vec<String>,
    pub files: Vec<String>,
    pub services: Vec<String>,
}

impl Added {
    /// False when it says too little, or when it would hit a program that people work with.
    pub fn is_fine(&self) -> bool {
        let number = self.id.strip_prefix(ADDED).unwrap_or_default();
        let fields = [&self.products, &self.files, &self.services];
        (1..=9).contains(&number.len())
            && number.bytes().all(|c| c.is_ascii_digit())
            && (1..=60).contains(&self.name.trim().chars().count())
            && !self.name.chars().any(char::is_control)
            && fields.iter().any(|field| !field.is_empty())
            && fields.iter().all(|field| field.len() <= MOST_PATTERNS)
            && fields.into_iter().flatten().all(|pattern| is_clear(pattern))
            && !everyday().iter().any(|marks| self.is_it(marks))
    }

    fn is_it(&self, marks: &Marks) -> bool {
        any(&self.products, &marks.products)
            || any(&self.files, &marks.files)
            || any(&self.services, &marks.services)
    }
}

/// At least four letters or numbers, without the end of a file name.
fn is_clear(pattern: &str) -> bool {
    let name = [".exe", ".msi", ".com"].iter().find_map(|end| pattern.strip_suffix(end));
    let sure = name.unwrap_or(pattern).chars().filter(|c| c.is_alphanumeric()).count();
    sure >= 4
        && pattern.chars().count() <= 80
        && pattern == pattern.to_lowercase()
        && pattern == pattern.trim()
        && !pattern.chars().any(char::is_control)
}

fn lines(list: &'static str) -> impl Iterator<Item = &'static str> {
    let lines = list.lines().map(str::trim);
    lines.filter(|line| !line.is_empty() && !line.starts_with('#'))
}

fn words(field: Option<&'static str>) -> Vec<&'static str> {
    let words = field.unwrap_or_default().split(';').map(str::trim);
    words.filter(|word| !word.is_empty()).collect()
}

/// Programs that are none of these tools (everyday.txt).
fn everyday() -> &'static [Marks] {
    static EVERYDAY: OnceLock<Vec<Marks>> = OnceLock::new();
    let texts = |field| words(field).into_iter().map(str::to_owned).collect();
    EVERYDAY.get_or_init(|| {
        lines(include_str!("everyday.txt"))
            .map(|line| {
                let mut fields = line.split('|');
                Marks {
                    makers: texts(fields.next()),
                    products: texts(fields.next()),
                    files: texts(fields.next()),
                    services: texts(fields.next()),
                }
            })
            .collect()
    })
}

fn read(list: &'static str) -> Vec<Tool> {
    lines(list)
        .map(|line| {
            let mut fields = line.split('|').map(str::trim);
            Tool {
                id: fields.next().unwrap_or_default(),
                name: fields.next().unwrap_or_default(),
                makers: words(fields.next()),
                products: words(fields.next()),
                files: words(fields.next()),
                services: words(fields.next()),
            }
        })
        .collect()
}

pub fn tools() -> &'static [Tool] {
    static TOOLS: OnceLock<Vec<Tool>> = OnceLock::new();
    TOOLS.get_or_init(|| read(include_str!("list.txt")))
}

pub fn is_tool(id: &str) -> bool {
    tools().iter().any(|tool| tool.id == id)
}

/// What a tool is called, as long as nobody has seen it on this computer.
pub fn name_of(id: &str) -> &'static str {
    let name = tools().iter().find(|tool| tool.id == id).map(|tool| tool.name);
    name.filter(|name| !name.is_empty()).unwrap_or("A remote access tool")
}

/// `*` is any text, also none, and `?` is any one letter. Both texts are in small letters.
fn fits(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let (mut p, mut t) = (0, 0);
    // Where the last star stands, and how much of the text it has taken so far.
    let mut star: Option<(usize, usize)> = None;
    while t < text.len() {
        if p < pattern.len() && pattern[p] == '*' {
            star = Some((p, t));
            p += 1;
        } else if p < pattern.len() && (pattern[p] == '?' || pattern[p] == text[t]) {
            p += 1;
            t += 1;
        } else if let Some((at, taken)) = star {
            star = Some((at, taken + 1));
            p = at + 1;
            t = taken + 1;
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|c| *c == '*')
}

fn any(patterns: &[impl AsRef<str>], texts: &[String]) -> bool {
    texts.iter().any(|text| {
        let text = text.trim().to_lowercase();
        !text.is_empty() && patterns.iter().any(|pattern| fits(pattern.as_ref(), &text))
    })
}

fn first(texts: &[String]) -> Option<String> {
    let text = texts.iter().map(|text| text.trim()).find(|text| !text.is_empty())?;
    Some(text.chars().take(80).collect())
}

/// The tool with these marks, or None.
pub fn tool_of(marks: &Marks) -> Option<Known> {
    let tool = tools().iter().find(|tool| {
        any(&tool.makers, &marks.makers)
            || any(&tool.products, &marks.products)
            || any(&tool.files, &marks.files)
            || any(&tool.services, &marks.services)
    })?;
    let name = match tool.name {
        "" => first(&marks.products).or_else(|| first(&marks.files)).unwrap_or_default(),
        name => name.to_owned(),
    };
    Some(Known {
        tool: tool.id.to_owned(),
        name,
    })
}

/// True when the program is from Windows itself, from this app, from the bookkeeping, or from a
/// maker of virus protection. Whatever stands in the console, these are left alone.
pub fn is_protected(makers: &[String]) -> bool {
    const PROTECTED: &[&str] = &[
        "microsoft*",
        "soni interiors*",
        "intuit*",
        "avast*",
        "avg *",
        "avira*",
        "bitdefender*",
        "blackberry*",
        "broadcom*",
        "carbon black*",
        "check point software*",
        "crowdstrike*",
        "cylance*",
        "eset*",
        "f-secure*",
        "g data*",
        "gen digital*",
        "huntress*",
        "kaspersky*",
        "malwarebytes*",
        "mcafee*",
        "musarubra*",
        "norton*",
        "open text*",
        "opentext*",
        "panda security*",
        "sentinel labs*",
        "sentinelone*",
        "sophos*",
        "symantec*",
        "trellix*",
        "trend micro*",
        "watchguard*",
        "webroot*",
        "withsecure*",
    ];
    any(PROTECTED, makers)
}

/// True for every copy of this app, also for one that runs without being installed, and for its
/// installers. Those up to 1.6.1 do not say who has made them.
pub fn is_this_app(marks: &Marks) -> bool {
    let says_nobody = marks.makers.iter().all(|maker| maker.trim().is_empty());
    any(&["soni desktop*"], &marks.products)
        && (any(&["soni interiors*"], &marks.makers)
            || (says_nobody && any(&["sonidesktop.exe"], &marks.files)))
}

/// True for the program with which Windows shows the windows of its own Linux. Its maker uses the
/// app for remote desktops for it, but it reaches no other computer.
pub fn is_of_linux(known: &Known, path: &str) -> bool {
    let path = path.to_lowercase();
    known.tool == "microsoft-remote-desktop"
        && (path.ends_with(r"\wsl\msrdc.exe") || path.contains("windowssubsystemforlinux"))
}

/// The tool from the console with these marks, or None.
pub fn added_of(marks: &Marks, more: &[Added]) -> Option<Known> {
    if is_protected(&marks.makers) {
        return None;
    }
    let one = more.iter().find(|one| one.is_it(marks))?;
    Some(Known {
        tool: one.id.clone(),
        name: one.name.trim().to_owned(),
    })
}

/// Something that is not in the list, but sounds like a remote access tool. The parts of Windows
/// and other programs from Microsoft do not count.
pub fn sounds_like_one(marks: &Marks) -> Option<Known> {
    let name = marks.products.iter().find(|name| any(SOUNDS_LIKE_ONE, std::slice::from_ref(name)))?;
    if any(&["microsoft*"], &marks.makers) {
        return None;
    }
    Some(Known {
        tool: OTHER.to_owned(),
        name: first(std::slice::from_ref(name))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn texts(list: &str) -> Vec<String> {
        let list = list.split(';').map(str::trim).filter(|text| !text.is_empty());
        list.map(str::to_owned).collect()
    }

    fn marks(makers: &str, products: &str, files: &str, services: &str) -> Marks {
        Marks {
            makers: texts(makers),
            products: texts(products),
            files: texts(files),
            services: texts(services),
        }
    }

    fn id(marks: &Marks) -> Option<String> {
        tool_of(marks).or_else(|| sounds_like_one(marks)).map(|known| known.tool)
    }

    #[test]
    fn soni_tools_patterns() {
        for (pattern, text) in [
            ("anydesk*", "anydesk"),
            ("anydesk*.exe", "anydesk (1).exe"),
            ("*vnc*", "tightvnc viewer"),
            ("a?c", "abc"),
            ("*ab*ab*c", "xxabyabab_c"),
            ("**", "x"),
            ("上海*", "上海贝锐信息"),
            ("vnc? server*", "vnc® server 7"),
        ] {
            assert!(fits(pattern, text), "{pattern} {text}");
        }
        for (pattern, text) in [
            ("anydesk", "anydesk.exe"),
            ("anydesk*.exe", "anydesk.exe.txt"),
            ("a?c", "ac"),
            ("?", ""),
            ("*ab*c", "xxac"),
            ("parsec", "parsecs"),
        ] {
            assert!(!fits(pattern, text), "{pattern} {text}");
        }
    }

    #[test]
    fn soni_tools_list_is_in_order() {
        assert!(tools().len() > 90);
        let mut seen = HashSet::new();
        for tool in tools() {
            let id = tool.id;
            assert!(seen.insert(id), "{id} is there twice");
            assert!(id.len() > 2 && id.len() <= 40, "{id}");
            assert!(id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'), "{id}");
            assert!(id != OTHER && !id.starts_with("windows"), "{id}");
            assert_eq!(tool.name.is_empty(), id == "rust-desk", "{id}");
            assert!(!tool.products.is_empty() || !tool.makers.is_empty(), "{id}");
            assert!(!tool.files.is_empty(), "{id}");
            let all = [&tool.makers, &tool.products, &tool.files, &tool.services];
            for pattern in all.into_iter().flatten() {
                assert_eq!(*pattern, pattern.to_lowercase(), "{id}");
                let sure = pattern.chars().filter(|c| !matches!(c, '*' | '?' | ' ')).count();
                assert!(sure >= 3, "{id}: {pattern} says too little");
            }
        }
        // Every line has six fields, and nothing else uses the sign between them.
        let lines = include_str!("list.txt").lines();
        for line in lines.filter(|line| !line.is_empty() && !line.starts_with('#')) {
            assert_eq!(line.matches('|').count(), 5, "{line}");
        }
    }

    #[test]
    fn soni_tools_are_recognized() {
        for (tool, makers, products, files, services) in [
            ("anydesk", "AnyDesk Software GmbH", "AnyDesk", "AnyDesk.exe", ""),
            ("anydesk", "philandro Software GmbH", "", "support.exe", ""),
            ("anydesk", "", "", "AnyDesk (2).exe", ""),
            ("anydesk", "", "", "", "AnyDesk-1a2b3c4d"),
            ("teamviewer", "TeamViewer Germany GmbH", "TeamViewer", "TeamViewer_Service.exe", ""),
            ("teamviewer", "", "", "TeamViewerQS_x64.exe", ""),
            ("chrome-remote-desktop", "Google LLC", "Chrome Remote Desktop; Host Process", "remoting_host.exe", ""),
            ("splashtop", "Splashtop Inc.", "", "SRServer.exe", "SplashtopRemoteService"),
            ("realvnc", "RealVNC Ltd", "VNC® Viewer", "vncviewer.exe", ""),
            ("ultravnc", "uvnc bvba", "", "vncviewer.exe", ""),
            ("tightvnc", "GlavSoft LLC.", "TightVNC Server", "tvnserver.exe", "tvnserver"),
            ("tigervnc", "", "TigerVNC Viewer", "vncviewer.exe", ""),
            ("vnc", "", "TurboVNC Viewer", "vncviewer.exe", ""),
            ("screenconnect", "ConnectWise, LLC", "ScreenConnect", "ScreenConnect.ClientService.exe", "ScreenConnect Client (0123456789abcdef)"),
            ("connectwise", "ConnectWise, LLC", "ConnectWise Automate", "LTSVC.exe", "LTService"),
            ("logmein", "LogMeIn, Inc.", "LogMeIn", "LogMeIn.exe", "LogMeIn"),
            ("logmein-rescue", "GoTo Technologies USA, LLC", "LogMeIn Rescue", "Support-LogMeInRescue.exe", ""),
            ("goto-resolve", "GoTo Technologies USA, LLC", "GoTo Resolve", "GoToResolveUnattended.exe", "GoToResolve_123"),
            ("zoho-assist", "ZOHO Corporation Private Limited", "", "ZA_Connect.exe", ""),
            ("meshcentral", "", "MeshCentral Background Service Agent", "office.exe", ""),
            ("meshcentral", "", "", "MeshAgent.exe", "Mesh Agent"),
            ("supremo", "Nanosystems S.r.l.", "Supremo Remote Desktop", "Supremo.exe", ""),
            ("radmin", "Famatech Corp.", "Radmin Viewer", "Radmin.exe", ""),
            ("todesk", "", "ToDesk", "ToDesk_Service.exe", "ToDesk_Service"),
            ("remote-utilities", "", "Remote Utilities - Host", "rutserv.exe", "RManService"),
            ("rdp-wrapper", "", "", "RDPWInst.exe", ""),
            ("microsoft-remote-desktop", "Microsoft Corporation", "Remote Desktop", "msrdcw.exe", ""),
            ("devolutions", "Devolutions Inc", "Remote Desktop Manager", "RemoteDesktopManager.exe", ""),
            ("other", "Somebody Ltd", "Fast Remote Support Client", "frs.exe", ""),
            ("other", "Citrix Systems, Inc.", "Citrix Workspace 2405", "", ""),
        ] {
            let found = id(&marks(makers, products, files, services));
            assert_eq!(found.as_deref(), Some(tool), "{makers}, {products}, {files}, {services}");
        }
    }

    #[test]
    fn soni_tools_linux_in_windows_is_none() {
        let app = tool_of(&marks("Microsoft Corporation", "Remote Desktop", "msrdc.exe", "")).unwrap();
        for path in [
            r"C:\Program Files\WSL\msrdc.exe",
            r"C:\Program Files\WindowsApps\MicrosoftCorporationII.WindowsSubsystemForLinux_2.0_x64\msrdc.exe",
        ] {
            assert!(is_of_linux(&app, path), "{path}");
        }
        for path in [r"C:\Program Files\Remote Desktop\msrdc.exe", r"C:\WSL\msrdcw.exe", "msrdc.exe", ""] {
            assert!(!is_of_linux(&app, path), "{path}");
        }
        let renamed = tool_of(&marks("", "AnyDesk", "msrdc.exe", "")).unwrap();
        assert!(!is_of_linux(&renamed, r"C:\Program Files\WSL\msrdc.exe"));
    }

    #[test]
    fn soni_tools_base_program_has_the_name_that_it_gives_itself() {
        let base = ["Rust", "Desk"].concat();
        let own = marks("", &base, &format!("{base}-1.4.exe"), "");
        assert_eq!(tool_of(&own).map(|known| (known.tool, known.name)), Some(("rust-desk".to_owned(), base.clone())));
        let file = marks("", "", &format!("{base}-1.4.exe"), "");
        assert_eq!(tool_of(&file).map(|known| known.name), Some(format!("{base}-1.4.exe")));
    }

    #[test]
    fn soni_tools_leave_everything_else_alone() {
        assert!(everyday().len() > 70);
        for marks in everyday() {
            assert_eq!(id(marks), None, "{marks:?}");
        }
        for odd in [marks("", "", "", ""), marks(" ", " ", " ", " ")] {
            assert_eq!(id(&odd), None, "{odd:?}");
        }
        // Every line has four fields, and nothing else uses the sign between them.
        for line in lines(include_str!("everyday.txt")) {
            assert_eq!(line.matches('|').count(), 3, "{line}");
        }
    }

    fn added(products: &str, files: &str, services: &str) -> Added {
        Added {
            id: "own-7".to_owned(),
            name: "Fast Support".to_owned(),
            products: texts(products),
            files: texts(files),
            services: texts(services),
        }
    }

    #[test]
    fn soni_tools_from_the_console_say_enough() {
        for one in [
            added("fast support*", "", ""),
            added("", "fastsup*.exe", ""),
            added("", "", "fastsupport"),
            added("fast support*; *fast helper*", "fs-client.exe; fs-host?.exe", "fast support service"),
            added("", "abcd.exe", ""),
            added("быстрая*", "", ""),
        ] {
            assert!(one.is_fine(), "{one:?}");
        }
        for one in [
            added("", "", ""),
            added("*", "", ""),
            added("", "*.exe", ""),
            added("", "a*.exe", ""),
            added("", "abc.exe", ""),
            added("", "????????.exe", ""),
            added("Fast Support", "", ""),
            added(&"a".repeat(81), "", ""),
            added("a1a1; a2a2; a3a3; a4a4; a5a5; a6a6; a7a7; a8a8; a9a9", "", ""),
            // One that is fine does not help the other.
            added("fast support*; *", "", ""),
            // These would hit programs that people work with.
            added("quickbooks*", "", ""),
            added("*chrome*", "", ""),
            added("", "qbw*.exe", ""),
            added("", "explorer.exe", ""),
            added("", "*note*.exe; remote.exe", ""),
            added("", "sonidesktop*", ""),
            added("", "", "windefend"),
            added("", "", "*desktop*"),
            added("*support*", "", ""),
        ] {
            assert!(!one.is_fine(), "{one:?}");
        }
        let fine = added("fast support*", "", "");
        for id in ["", "own-", "own-x", "own-1x", "own--1", "own-1234567890", "anydesk", "7"] {
            let one = Added { id: id.to_owned(), ..fine.clone() };
            assert!(!one.is_fine(), "{id}");
        }
        for name in ["", " ", "a\nb", &"a".repeat(61)] {
            let one = Added { name: name.to_owned(), ..fine.clone() };
            assert!(!one.is_fine(), "{name}");
        }
    }

    #[test]
    fn soni_tools_from_the_console_are_recognized() {
        let more = [added("fast support*", "fsclient*.exe", "fastsupport")];
        let found = |makers: &str, products: &str, files: &str, services: &str| {
            let known = added_of(&marks(makers, products, files, services), &more)?;
            assert_eq!(known.name, "Fast Support");
            Some(known.tool)
        };
        assert_eq!(found("Somebody Ltd", "Fast Support Client", "x.exe", "").as_deref(), Some("own-7"));
        assert_eq!(found("", "", "FSClient (1).exe", "").as_deref(), Some("own-7"));
        assert_eq!(found("", "", "", "FastSupport").as_deref(), Some("own-7"));
        assert_eq!(found("Somebody Ltd", "Slow Support", "x.exe", "Other"), None);
        // Whatever they are called.
        for maker in ["Microsoft Corporation", "Soni Interiors", "Intuit, Inc.", "Malwarebytes Inc.", "AVG Technologies"] {
            assert_eq!(found(maker, "Fast Support Client", "fsclient.exe", "FastSupport"), None, "{maker}");
        }
        assert_eq!(added_of(&marks("", "Fast Support", "", ""), &[]), None);
    }

    #[test]
    fn soni_tools_copies_of_this_app() {
        assert!(is_this_app(&marks("Soni Interiors", "Soni Desktop", "sonidesktop.exe", "")));
        assert!(is_this_app(&marks("Soni Interiors", "Soni Desktop", "Soni-Desktop-Windows-install.exe", "")));
        assert!(!is_this_app(&marks("Somebody Ltd", "Soni Desktop", "sonidesktop.exe", "")));
        assert!(!is_this_app(&marks("Soni Interiors", "Something else", "sonidesktop.exe", "")));
        assert!(!is_this_app(&marks("", "", "sonidesktop.exe", "")));
        // An installer up to 1.6.1.
        assert!(is_this_app(&marks("", "Soni Desktop", "sonidesktop.exe", "")));
        assert!(!is_this_app(&marks("", "Soni Desktop", "tool.exe", "")));
    }

    #[test]
    fn soni_tools_a_long_name_is_cut() {
        let long = format!("Remote support {}", "é".repeat(300));
        let known = sounds_like_one(&marks("", &long, "", ""));
        assert_eq!(known.map(|known| known.name.chars().count()), Some(80));
    }
}
