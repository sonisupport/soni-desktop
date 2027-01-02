//! Looks for remote access tools on this computer: among the installed programs and services,
//! in everything that starts with Windows, among the running programs, and for single files in
//! the places where downloads end up. It changes nothing.

use super::{
    check,
    finds::{Trace, What},
    hints::{self, Hint, Place},
    list::{self, Added, Known, Marks},
    read,
};
use hbb_common::{bail, log, ResultType};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    ffi::c_void,
    fs,
    io::{self, Read},
    os::windows::{fs::MetadataExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    ptr::null_mut,
    time::{Duration, Instant, UNIX_EPOCH},
};
use windows::{
    core::{Error, HSTRING, PWSTR},
    Win32::{
        Foundation::{CloseHandle, HANDLE, UNICODE_STRING},
        Storage::FileSystem::{
            GetFileVersionInfoExW, GetFileVersionInfoSizeExW, VerQueryValueW, FILE_VER_GET_NEUTRAL,
        },
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
                TH32CS_SNAPPROCESS,
            },
            Environment::ExpandEnvironmentStringsW,
            SystemInformation::GetSystemDirectoryW,
            Threading::{
                GetCurrentThread, OpenProcess, QueryFullProcessImageNameW, SetThreadPriority,
                PROCESS_ACCESS_RIGHTS, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
                THREAD_MODE_BACKGROUND_BEGIN,
            },
        },
    },
};
use winreg::{
    enums::{HKEY_LOCAL_MACHINE, HKEY_USERS},
    RegKey,
};

/// The three ways into a computer that Windows brings along.
pub const REMOTE_DESKTOP: &str = "windows-remote-desktop";
pub const REMOTE_ASSISTANCE: &str = "windows-remote-assistance";
pub const QUICK_ASSIST: &str = "quick-assist";

/// Windows' own switches for the first two. Remote Desktop is off at 1, because this one says that
/// nobody may come in. Remote Assistance is off at 0.
pub const DESKTOP_KEY: &str = r"SYSTEM\CurrentControlSet\Control\Terminal Server";
pub const DESKTOP_VALUE: &str = "fDenyTSConnections";
pub const ASSISTANCE_KEY: &str = r"SYSTEM\CurrentControlSet\Control\Remote Assistance";
pub const ASSISTANCE_VALUE: &str = "fAllowToGetHelp";

const QUICK_ASSIST_FILE: &str = "quickassist.exe";
const WINDOWS_NOW: &str = r"Microsoft\Windows\CurrentVersion";
const STARTUP_FOLDER: &str = r"Microsoft\Windows\Start Menu\Programs\Startup";
const SERVICES: &str = r"SYSTEM\CurrentControlSet\Services";
/// Every person with a folder on this computer stands here.
pub const PROFILES: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";
/// What Windows answers when something does not fit.
pub const TOO_LONG: i32 = 234;

/// The search for single files ends after so long or so many, whatever comes first.
const LONGEST: Duration = Duration::from_secs(180);
const MOST_FILES: usize = 5000;
/// Shortcuts and tasks are small. Whatever is larger is something else.
const MOST_BYTES: u64 = 256 * 1024;
const MOST_KNOWN: usize = 20_000;
/// So many entries of one list are read. People can write some of these lists themselves.
const MOST_LINES: usize = 2000;
/// One of Windows' own tools that needs longer hangs.
const LONGEST_RUN: Duration = Duration::from_secs(120);

/// Folders in which no downloads end up, or far too many files.
const LEFT_OUT: &[&str] = &[
    "$recycle.bin",
    "config.msi",
    "msocache",
    "node_modules",
    "package cache",
    "packages",
    "perflogs",
    "recovery",
    "system volume information",
    "user data",
    "windowsapps",
];

pub fn machine() -> RegKey {
    RegKey::predef(HKEY_LOCAL_MACHINE)
}

pub fn users() -> RegKey {
    RegKey::predef(HKEY_USERS)
}

/// The kind and the bytes of a value in the registry. More than `most` bytes are an error, so
/// nobody can fill the memory of this app.
fn bytes_in(key: &RegKey, name: &str, most: usize) -> io::Result<(u32, Vec<u8>)> {
    let name = HSTRING::from(name);
    let (mut kind, mut length) = (0, most as u32);
    let mut bytes = vec![0u8; most];
    let result = unsafe {
        winapi::um::winreg::RegQueryValueExW(
            key.raw_handle(),
            name.as_ptr(),
            null_mut(),
            &mut kind,
            bytes.as_mut_ptr(),
            &mut length,
        )
    };
    if result != 0 {
        return Err(io::Error::from_raw_os_error(result));
    }
    bytes.truncate(length as usize);
    Ok((kind, bytes))
}

fn text(key: &RegKey, name: &str) -> String {
    use winapi::um::winnt::{REG_EXPAND_SZ, REG_SZ};
    /// No command line is longer.
    const MOST: usize = 2 * 32_768;
    match bytes_in(key, name, MOST) {
        Ok((REG_SZ | REG_EXPAND_SZ, bytes)) => {
            let letters = bytes.chunks_exact(2).map(|two| u16::from_le_bytes([two[0], two[1]]));
            let letters: Vec<u16> = letters.take_while(|c| *c != 0).collect();
            String::from_utf16_lossy(&letters)
        }
        _ => String::new(),
    }
}

/// Windows' note whether something may start with it. A real one has 12 bytes.
pub fn note_of(everybody: bool, list: &str, name: &str) -> io::Result<Vec<u8>> {
    let (_, note) = bytes_in(&root(everybody).open_subkey(list)?, name, 64)?;
    Ok(note)
}

/// The names of all values in a list. Everybody can write names of thousands of letters, and that is
/// too much for winreg.
fn names_in(key: &RegKey) -> Vec<String> {
    /// Windows allows 16383.
    const LONGEST_NAME: usize = 16 * 1024;
    /// Nobody calls a program like that. The name would only fill the notes.
    const TOO_MUCH: usize = 1024;
    let mut names = Vec::new();
    let mut name = vec![0u16; LONGEST_NAME];
    for index in 0..MOST_LINES as u32 {
        let mut length = name.len() as u32;
        let result = unsafe {
            winapi::um::winreg::RegEnumValueW(
                key.raw_handle(),
                index,
                name.as_mut_ptr(),
                &mut length,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        // At the end of the list, too.
        if result != 0 {
            break;
        }
        let name = name.get(..length as usize).unwrap_or_default();
        if name.len() <= TOO_MUCH {
            names.push(String::from_utf16_lossy(name));
        }
    }
    names
}

fn number(key: &RegKey, name: &str) -> Option<u32> {
    key.get_value(name).ok()
}

/// The people whose part of the registry is open: everybody who is signed in.
fn people() -> Vec<String> {
    let all = users();
    let person = |name: &String| {
        (name.starts_with("S-1-5-21-") || name.starts_with("S-1-12-1-")) && !name.contains('_')
    };
    read::good(all.enum_keys()).filter(person).collect()
}

/// Every person with a folder on this computer: the number in the registry and the folder.
pub fn profiles() -> Vec<(String, PathBuf)> {
    let Ok(list) = machine().open_subkey(PROFILES) else {
        return Vec::new();
    };
    let folder = |name: String| {
        let place = text(&list.open_subkey(&name).ok()?, "ProfileImagePath");
        let is_person = name.starts_with("S-1-5-21-") || name.starts_with("S-1-12-1-");
        (is_person && !place.is_empty()).then(|| (name, PathBuf::from(whole(&place, ""))))
    };
    read::good(list.enum_keys()).filter_map(folder).collect()
}

/// Their folders, by number.
fn homes() -> HashMap<String, String> {
    let text = |(name, home): (String, PathBuf)| (name, home.to_string_lossy().into_owned());
    profiles().into_iter().map(text).collect()
}

/// The folder with Windows' own tools.
fn tools() -> ResultType<PathBuf> {
    let mut folder = [0u16; 260];
    let length = unsafe { GetSystemDirectoryW(Some(&mut folder)) } as usize;
    match folder.get(..length) {
        Some(folder) if length > 0 => Ok(PathBuf::from(String::from_utf16(folder)?)),
        _ => bail!("the folder of Windows is not known"),
    }
}

/// Runs one of Windows' own tools without a window, and gives back what it says. One that hangs is
/// ended after a while.
pub fn run(name: &str, words: &[&str]) -> ResultType<Vec<u8>> {
    let start = Instant::now();
    let mut tool = Command::new(tools()?.join(name))
        .args(words)
        .creation_flags(winapi::um::winbase::CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut out = tool.stdout.take();
    let listen = move || {
        let mut said = Vec::new();
        if let Some(out) = &mut out {
            out.read_to_end(&mut said).ok();
        }
        said
    };
    let listener = std::thread::Builder::new().name("soni_tools_run".to_owned()).spawn(listen)?;
    let status = loop {
        if let Some(status) = tool.try_wait()? {
            break status;
        }
        if start.elapsed() > LONGEST_RUN {
            tool.kill().ok();
            bail!("{name} {} takes too long", words.join(" "));
        }
        std::thread::sleep(Duration::from_millis(30));
    };
    if !status.success() {
        bail!("{name} {}: {:?}", words.join(" "), status.code());
    }
    Ok(listener.join().unwrap_or_default())
}

/// True only when it is sure that there is no such task any more.
pub fn is_task_gone(name: &str) -> bool {
    let file = tools().map(|tools| tools.join("Tasks").join(name.trim_start_matches('\\')));
    file.map_or(false, |file| matches!(file.try_exists(), Ok(false)))
}

/// False while nobody can tell what this program is: in the middle of an update, when its drive is
/// not plugged in, or as long as it is only in the cloud.
fn is_settled(program: &str) -> bool {
    const SETTLES: Duration = Duration::from_secs(10 * 60);
    if !check::is_here(program) {
        // Of a program on another computer only the name counts.
        return !check::is_unplugged(program);
    }
    // Without a file, the folder above shows when that was different.
    let there = Path::new(program).ancestors().find_map(|path| fs::metadata(path).ok());
    there.map_or(false, |there| {
        let age = there.modified().ok().and_then(|at| at.elapsed().ok());
        (there.is_dir() || can_read(program, &there)) && age.map_or(false, |age| age > SETTLES)
    })
}

/// Folders such as `C:\ProgramData`. Windows itself names them for everybody.
fn folder(variable: &str, usual: &str) -> PathBuf {
    std::env::var_os(variable).map_or_else(|| PathBuf::from(usual), PathBuf::from)
}

fn windows_folder() -> PathBuf {
    folder("SystemRoot", r"C:\Windows")
}

/// Puts in what stands for names such as `%ProgramFiles%`. `home` is the folder of the person to
/// whom the text belongs, or nothing.
fn whole(text: &str, home: &str) -> String {
    if !text.contains('%') {
        return text.to_owned();
    }
    let text = &read::at_home(text, home);
    let mut long = vec![0u16; 4096];
    let length = unsafe { ExpandEnvironmentStringsW(&HSTRING::from(text), Some(&mut long)) };
    // The last one is the zero at the end.
    match long.get(..(length as usize).saturating_sub(1)) {
        Some(long) if length > 0 => String::from_utf16_lossy(long),
        _ => text.to_owned(),
    }
}

/// A program name as services have it: from Windows' folder, or with words that stand for it.
fn full_path(program: &str) -> String {
    let small = program.to_ascii_lowercase();
    let windows = windows_folder();
    let inside = |rest: Option<&str>| {
        let rest = rest.unwrap_or_default().trim_start_matches('\\');
        windows.join(rest).to_string_lossy().into_owned()
    };
    if small.starts_with(r"\systemroot\") {
        return inside(program.get(12..));
    }
    if small.starts_with(r"system32\") || small.starts_with(r"syswow64\") {
        return inside(Some(program));
    }
    program.to_owned()
}

/// The programs in a line of Windows' lists, each with its whole path.
fn programs_of(line: &str, home: &str) -> Vec<String> {
    let programs = read::programs_in(&whole(line, home));
    programs.iter().map(|program| full_path(program)).collect()
}

/// What a file says about itself: who made it, what it is called, and its version.
fn about(path: &str) -> Option<(Marks, String)> {
    let path = HSTRING::from(path);
    let mut nothing = 0;
    let size = unsafe { GetFileVersionInfoSizeExW(FILE_VER_GET_NEUTRAL, &path, &mut nothing) };
    if size == 0 || size > 1024 * 1024 {
        return None;
    }
    // Numbers of four bytes, so that it starts at a place that suits Windows.
    let mut data = vec![0u32; size as usize / 4 + 1];
    let block = data.as_mut_ptr() as *mut c_void;
    unsafe { GetFileVersionInfoExW(FILE_VER_GET_NEUTRAL, &path, None, size, block) }.ok()?;
    let end = block as usize + size as usize;
    // A text has its length in letters, the list of languages has it in bytes.
    let ask = |what: &str, bytes: usize| -> Option<&[u16]> {
        let (mut at, mut length) = (std::ptr::null_mut(), 0);
        let there = unsafe {
            VerQueryValueW(block as *const c_void, &HSTRING::from(what), &mut at, &mut length)
        };
        if !there.as_bool() || at.is_null() || length == 0 {
            return None;
        }
        // Some programs count wrong here. Nothing is read from behind the end.
        let most = end.saturating_sub(at as usize) / 2;
        let length = (length as usize / bytes).min(most);
        Some(unsafe { std::slice::from_raw_parts(at as *const u16, length) })
    };
    let mut languages: Vec<String> = Vec::new();
    if let Some(numbers) = ask(r"\VarFileInfo\Translation", 2) {
        for two in numbers.chunks_exact(2).take(8) {
            languages.push(format!("{:04x}{:04x}", two[0], two[1]));
        }
    }
    // Some programs say nothing or something wrong about it.
    languages.extend(["040904b0", "040904e4", "000004b0"].map(str::to_owned));
    let word = |name: &str| -> Option<String> {
        languages.iter().find_map(|language| {
            let text = ask(&format!(r"\StringFileInfo\{language}\{name}"), 1)?;
            let text = text.split(|c| *c == 0).next().unwrap_or_default();
            let text = String::from_utf16_lossy(text).trim().to_owned();
            (!text.is_empty()).then_some(text)
        })
    };
    let words = |names: &[&str]| names.iter().filter_map(|name| word(name)).collect();
    let marks = Marks {
        makers: words(&["CompanyName"]),
        products: words(&["ProductName", "FileDescription"]),
        files: words(&["OriginalFilename"]),
        services: Vec::new(),
    };
    let version = word("ProductVersion").or_else(|| word("FileVersion"));
    Some((marks, short(&version.unwrap_or_default())))
}

fn short(version: &str) -> String {
    version.trim().chars().take(40).collect()
}

/// Who signed a file. Whether the signature is a good one does not matter here: a program does
/// not get better by it.
pub fn signer(path: &str) -> Vec<String> {
    use winapi::um::wincrypt::*;
    let mut names = Vec::new();
    let path = HSTRING::from(path);
    let (mut store, mut message) = (std::ptr::null_mut(), std::ptr::null_mut());
    unsafe {
        let there = CryptQueryObject(
            CERT_QUERY_OBJECT_FILE,
            path.as_ptr() as *const _,
            CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED,
            CERT_QUERY_FORMAT_FLAG_BINARY,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut store,
            &mut message,
            std::ptr::null_mut(),
        );
        if there == 0 {
            return names;
        }
        let mut size = 0;
        let what = CMSG_SIGNER_CERT_INFO_PARAM;
        CryptMsgGetParam(message, what, 0, std::ptr::null_mut(), &mut size);
        let mut info = vec![0u64; size as usize / 8 + 1];
        if size > 0 && CryptMsgGetParam(message, what, 0, info.as_mut_ptr() as *mut _, &mut size) != 0
        {
            let card = CertFindCertificateInStore(
                store,
                X509_ASN_ENCODING | PKCS_7_ASN_ENCODING,
                0,
                CERT_FIND_SUBJECT_CERT,
                info.as_ptr() as *const _,
                std::ptr::null(),
            );
            if !card.is_null() {
                let organization = b"2.5.4.10\0".as_ptr() as *mut _;
                for (kind, which) in [
                    (CERT_NAME_ATTR_TYPE, organization),
                    (CERT_NAME_SIMPLE_DISPLAY_TYPE, std::ptr::null_mut()),
                ] {
                    let mut name = [0u16; 256];
                    let most = name.len() as u32;
                    CertGetNameStringW(card, kind, 0, which, name.as_mut_ptr(), most);
                    let name = name.split(|c| *c == 0).next().unwrap_or_default();
                    names.push(String::from_utf16_lossy(name));
                }
                CertFreeCertificateContext(card);
            }
        }
        CryptMsgClose(message);
        CertCloseStore(store, 0);
    }
    names
}

/// A file that was recognized.
#[derive(Debug, Clone)]
struct Seen {
    known: Known,
    version: String,
}

/// A running program that was recognized.
#[derive(Debug, Clone)]
pub struct Program {
    pub pid: u32,
    pub trace: Trace,
    /// True when a program has started it with which people open others.
    pub by_hand: bool,
}

impl Program {
    /// True while it takes the tool off this computer. It may finish that.
    pub fn is_remover(&self) -> bool {
        let command = Opened::new(self.pid, PROCESS_QUERY_LIMITED_INFORMATION).ok();
        let command = command.and_then(|program| program.command()).unwrap_or_default();
        read::is_remover(read::file_name(&self.trace.place), &command)
    }
}

/// Something through which a program starts on this computer.
pub struct Way {
    /// Without a name when it is none of these tools.
    pub trace: Trace,
    /// Everything that can tell which one it is.
    programs: Vec<String>,
}

impl Way {
    /// False while it may be taken for the wrong one.
    pub fn is_settled(&self) -> bool {
        self.programs.iter().all(|program| is_settled(program))
    }
}

fn trace(known: Known, version: String, place: String, what: What) -> Trace {
    Trace {
        tool: known.tool,
        name: known.name,
        version,
        place,
        what,
    }
}

pub struct Eyes {
    /// The folder of this app, and its program when it runs from elsewhere.
    own: Vec<String>,
    /// Files that were looked at, with size and time.
    files: HashMap<String, ((u64, u64), Option<Seen>)>,
    /// Every running program by number, parent and name, and what it is.
    programs: HashMap<(u32, u32, String), Option<Trace>>,
    /// The tools that the administrators have added.
    more: Vec<Added>,
    /// New programs that are in no list and lie where downloads end up.
    loose: Vec<String>,
}

impl Eyes {
    pub fn new(more: Vec<Added>) -> Self {
        let (_, folder, _, _) = crate::platform::get_install_info();
        let folder = format!(r"{}\", folder.trim_end_matches('\\'));
        let program = std::env::current_exe().map(|path| path.to_string_lossy().into_owned());
        Self {
            own: [folder, program.unwrap_or_default()]
                .iter()
                .map(|path| path.to_lowercase())
                .filter(|path| path.len() > 3)
                .collect(),
            files: HashMap::new(),
            programs: HashMap::new(),
            more,
            loose: Vec::new(),
        }
    }

    /// Learns which tools the administrators have added. True when that is news. Then everything
    /// has to be looked at again.
    pub fn learn(&mut self, more: &[Added]) -> bool {
        if self.more == more {
            return false;
        }
        self.more = more.to_vec();
        self.files.clear();
        self.programs.clear();
        true
    }

    /// The new programs from places where downloads end up, each of them once.
    pub fn loose(&mut self) -> Vec<String> {
        std::mem::take(&mut self.loose)
    }

    fn is_own(&self, path: &str) -> bool {
        let path = path.to_lowercase();
        self.own.iter().any(|own| path.starts_with(own))
    }

    /// What this file is. With `careful`, a program that only sounds like a remote access tool
    /// counts, too.
    fn file(&mut self, path: &str, careful: bool) -> Option<Seen> {
        if self.is_own(path) {
            return None;
        }
        // Of a file on another computer only the name counts (see `is_here`).
        let there = check::is_here(path).then(|| fs::metadata(path).ok()).flatten();
        let there = there.filter(|there| there.is_file());
        let state = there
            .as_ref()
            .map_or((0, 0), |there| (there.file_size(), there.last_write_time()));
        let key = path.to_lowercase();
        let seen = match self.files.get(&key) {
            Some((known, seen)) if *known == state => seen.clone(),
            _ => {
                let is_open = there.as_ref().map_or(false, |there| can_read(path, there));
                let seen = look_at(path, is_open, &self.more);
                // What cannot be read right now may say more the next time.
                if is_open || there.is_none() {
                    if self.files.len() > MOST_KNOWN {
                        self.files.clear();
                    }
                    self.files.insert(key, (state, seen.clone()));
                }
                seen
            }
        };
        seen.filter(|seen| careful || seen.known.tool != list::OTHER)
    }

    /// The first of these programs that is a remote access tool, and where it is.
    fn first_of(&mut self, programs: &[String]) -> Option<(Seen, String)> {
        programs.iter().find_map(|path| Some((self.file(path, true)?, path.clone())))
    }

    /// The remote access tools that run right now.
    pub fn programs(&mut self) -> Vec<Program> {
        let now = running();
        let there: HashSet<_> = now.iter().cloned().collect();
        self.programs.retain(|one, _| there.contains(one));
        let names: HashMap<u32, &str> =
            now.iter().map(|(pid, _, name)| (*pid, name.as_str())).collect();
        let mut found = Vec::new();
        for one in &now {
            let (pid, parent, name) = one;
            let starter = names.get(parent).copied();
            let what = match self.programs.get(one) {
                Some(what) => what.clone(),
                None => {
                    let path = path_of(*pid);
                    let what = self.program(name, path.clone());
                    if what.is_none() {
                        self.note(path, *parent, starter);
                    }
                    self.programs.insert(one.clone(), what.clone());
                    what
                }
            };
            found.extend(what.map(|trace| Program {
                pid: *pid,
                trace,
                by_hand: starter.map_or(false, hints::is_by_hand),
            }));
        }
        found
    }

    fn program(&mut self, name: &str, path: Option<String>) -> Option<Trace> {
        if name.eq_ignore_ascii_case(QUICK_ASSIST_FILE) {
            let known = Known {
                tool: QUICK_ASSIST.to_owned(),
                name: "Quick Assist".to_owned(),
            };
            return Some(trace(known, String::new(), path.unwrap_or_default(), What::Running));
        }
        let (seen, path) = match path {
            Some(path) => (self.file(&path, true)?, path),
            None => (look_at(name, false, &[])?, String::new()),
        };
        Some(trace(seen.known, seen.version, path, What::Running))
    }

    /// Keeps a program that is in no list when somebody has started it from a place where
    /// downloads end up. What the signature says takes a while, and is found out elsewhere.
    fn note(&mut self, path: Option<String>, parent: u32, starter: Option<&str>) {
        let Some(path) = path.filter(|path| check::is_here(path) && !self.is_own(path)) else {
            return;
        };
        let Some(place) = place_of(&path) else {
            return;
        };
        let starter = starter.map(|name| {
            let is_loose = path_of(parent).map_or(false, |path| place_of(&path).is_some());
            (name, is_loose)
        });
        if hints::counts(place, starter) {
            self.loose.push(path);
        }
    }

    /// The programs that use a port which is typical for remote access tools. Those that are found
    /// anyway do not count, nor do this app and the part of Windows behind its remote desktop.
    pub fn on_usual_ports(&self) -> Vec<Hint> {
        let found = hints::on_usual_ports(&check::connections());
        let hint = |(pid, what, port): (u32, &'static str, u16)| {
            // Windows itself has the first numbers. What has only just begun has its turn next time.
            let (program, known) = self.programs.iter().find(|(program, _)| program.0 == pid)?;
            if pid <= 4 || known.is_some() {
                return None;
            }
            let place = path_of(pid).unwrap_or_default();
            let is_service = read::file_name(&place).eq_ignore_ascii_case("svchost.exe");
            if self.is_own(&place) || (is_service && is_of_windows(&place)) {
                return None;
            }
            let name = if place.is_empty() { program.2.clone() } else { title_of(&place)? };
            Some(Hint {
                what,
                name,
                place,
                port,
            })
        };
        found.into_iter().filter_map(hint).collect()
    }

    /// What a line in one of Windows' lists stands for, with the version and the place of its
    /// program. What the program says about itself counts more than the words in the line.
    fn behind(&mut self, marks: &Marks, programs: &[String]) -> Option<(Known, String, String)> {
        let (seen, place) = match self.first_of(programs) {
            Some((seen, place)) => (Some(seen), place),
            None => (None, programs.last().cloned().unwrap_or_default()),
        };
        let is_sure = seen.as_ref().map_or(false, |seen| seen.known.tool != list::OTHER);
        let by_name = match is_sure {
            true => None,
            false => list::tool_of(marks).or_else(|| self.added(marks, programs)),
        };
        match (by_name, seen) {
            (Some(known), _) => Some((known, String::new(), place)),
            (None, Some(seen)) => Some((seen.known, seen.version, place)),
            (None, None) => Some((list::sounds_like_one(marks)?, String::new(), place)),
        }
    }

    /// A tool that the administrators have added. When the line does not say who made it, the
    /// program behind it has to, so that nobody can turn off a part of Windows by its name.
    fn added(&self, marks: &Marks, programs: &[String]) -> Option<Known> {
        let known = list::added_of(marks, &self.more)?;
        if marks.makers.iter().any(|maker| !maker.trim().is_empty()) {
            return Some(known);
        }
        let path = programs.last()?;
        if is_of_windows(path) || !check::is_here(path) {
            return None;
        }
        if !can_read(path, &fs::metadata(path).ok()?) {
            return None;
        }
        let mut makers = about(path).map_or(Vec::new(), |(marks, _)| marks.makers);
        makers.extend(signer(path));
        (!list::is_protected(&makers)).then_some(known)
    }

    /// Windows' list of installed programs.
    fn installed(&mut self) -> Vec<Trace> {
        let list = format!(r"{WINDOWS_NOW}\Uninstall");
        let mut lists = vec![
            (machine().open_subkey(format!(r"SOFTWARE\{list}")), String::new()),
            (machine().open_subkey(format!(r"SOFTWARE\WOW6432Node\{list}")), String::new()),
        ];
        let homes = homes();
        for person in people() {
            let home = homes.get(&person).cloned().unwrap_or_default();
            lists.push((users().open_subkey(format!(r"{person}\Software\{list}")), home));
        }
        let mut found = Vec::new();
        for (list, home) in lists {
            let Ok(list) = list else {
                continue;
            };
            for name in read::good(list.enum_keys()).take(MOST_LINES) {
                let Ok(line) = list.open_subkey(&name) else {
                    continue;
                };
                found.extend(self.installed_one(&name, &line, &home));
            }
        }
        found
    }

    fn installed_one(&mut self, name: &str, line: &RegKey, home: &str) -> Option<Trace> {
        let mut programs = programs_of(&text(line, "DisplayIcon"), home);
        programs.extend(programs_of(&text(line, "UninstallString"), home));
        let mut products = vec![text(line, "DisplayName")];
        if !name.starts_with('{') {
            products.push(name.to_owned());
        }
        let marks = Marks {
            makers: vec![text(line, "Publisher")],
            products,
            files: names_of(&programs),
            services: Vec::new(),
        };
        let (known, _, _) = self.behind(&marks, &programs)?;
        let folder = whole(&text(line, "InstallLocation"), home);
        let place = match folder.trim().trim_matches('"') {
            "" => programs.iter().find(|program| program.contains('\\')).cloned(),
            folder => Some(folder.to_owned()),
        };
        let version = short(&text(line, "DisplayVersion"));
        Some(trace(known, version, place.unwrap_or_default(), What::Installed))
    }

    fn services(&mut self) -> Vec<Way> {
        let Ok(all) = machine().open_subkey(SERVICES) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for name in read::good(all.enum_keys()) {
            if let Ok(line) = all.open_subkey(&name) {
                found.extend(self.service(name, &line));
            }
        }
        found
    }

    fn service(&mut self, name: String, line: &RegKey) -> Option<Way> {
        /// A program of its own, or one that several services share. Everything else is a driver.
        const PROGRAMS: u32 = 0x30;
        const BY_ITSELF: u32 = 2;
        if number(line, "Type")? & PROGRAMS == 0 {
            return None;
        }
        let programs = programs_of(&text(line, "ImagePath"), "");
        let place = programs.first().cloned().unwrap_or_default();
        // The parts of Windows share one program. What they are is known.
        if self.is_own(&place) || read::file_name(&place).eq_ignore_ascii_case("svchost.exe") {
            return None;
        }
        let marks = Marks {
            // A name that begins with @ stands in some file.
            products: Some(text(line, "DisplayName"))
                .filter(|name| !name.starts_with('@'))
                .into_iter()
                .collect(),
            files: names_of(&programs),
            services: vec![name.clone()],
            makers: Vec::new(),
        };
        // What is none of these tools comes along without a name.
        let (known, version, _) = self.behind(&marks, &programs).unwrap_or_default();
        let auto = number(line, "Start") == Some(BY_ITSELF);
        let trace = trace(known, version, place, What::Service { name, auto });
        Some(Way { trace, programs })
    }

    /// The lines in the registry and the two kinds of folders with programs that start as soon as
    /// somebody signs in.
    fn starts(&mut self) -> Vec<Way> {
        let run = format!(r"{WINDOWS_NOW}\Run");
        let (run32, home) = (format!(r"SOFTWARE\WOW6432Node\{run}"), String::new());
        let mut lists = vec![
            (true, format!(r"SOFTWARE\{run}"), approved("SOFTWARE", "Run"), home.clone()),
            (true, run32, approved("SOFTWARE", "Run32"), home),
        ];
        let (people, homes) = (people(), homes());
        for person in &people {
            let software = format!(r"{person}\Software");
            let home = homes.get(person).cloned().unwrap_or_default();
            lists.push((false, format!(r"{software}\{run}"), approved(&software, "Run"), home));
        }
        let mut found = Vec::new();
        for (everybody, list, note, home) in lists {
            let Ok(list) = root(everybody).open_subkey(list) else {
                continue;
            };
            for name in names_in(&list) {
                let programs = programs_of(&text(&list, &name), &home);
                found.extend(self.start(everybody, &note, name.clone(), &name, programs));
            }
        }

        let common = folder("ProgramData", r"C:\ProgramData").join(STARTUP_FOLDER);
        let mut folders = vec![(true, common, approved("SOFTWARE", "StartupFolder"))];
        for (person, folder) in profiles() {
            // Whoever is not signed in has no open registry, and so no place for the note.
            let signed_in = people.contains(&person);
            let note = signed_in.then(|| approved(&format!(r"{person}\Software"), "StartupFolder"));
            let folder = folder.join(r"AppData\Roaming").join(STARTUP_FOLDER);
            folders.push((false, folder, note.unwrap_or_default()));
        }
        for (everybody, folder, note) in folders {
            let all = read::good(fs::read_dir(folder).into_iter().flatten());
            for file in all.take(MOST_LINES) {
                // Links to other places do not count.
                if !file.file_type().map_or(false, |kind| kind.is_file()) {
                    continue;
                }
                let path = file.path();
                let name = file.file_name().to_string_lossy().into_owned();
                let is_shortcut = name.to_lowercase().ends_with(".lnk");
                let programs = match is_shortcut.then(|| bytes_of(&path)) {
                    Some(Ok(bytes)) => read::programs_in_shortcut(&bytes),
                    // A program, or a shortcut that cannot be read right now.
                    _ => vec![path.to_string_lossy().into_owned()],
                };
                let title = name.rsplit_once('.').map_or(name.as_str(), |(title, _)| title);
                let title = title.to_owned();
                found.extend(self.start(everybody, &note, name, &title, programs));
            }
        }
        found
    }

    fn start(
        &mut self,
        everybody: bool,
        note: &str,
        name: String,
        title: &str,
        programs: Vec<String>,
    ) -> Option<Way> {
        let (known, version, place) = self.by_command(title, &programs)?;
        let on = note_of(everybody, note, &name).map_or(true, |note| read::may_start(&note));
        let what = What::Start {
            everybody,
            note: note.to_owned(),
            name,
            on,
        };
        let trace = trace(known, version, place, what);
        Some(Way { trace, programs })
    }

    /// What a command stands for. None for this app, and without a name for something that is none of
    /// these tools.
    fn by_command(&mut self, title: &str, programs: &[String]) -> Option<(Known, String, String)> {
        if programs.iter().any(|program| self.is_own(program)) {
            return None;
        }
        let marks = Marks {
            products: vec![title.to_owned()],
            files: names_of(programs),
            ..Default::default()
        };
        let place = programs.last().cloned().unwrap_or_default();
        let nothing = (Known::default(), String::new(), place);
        Some(self.behind(&marks, programs).unwrap_or(nothing))
    }

    fn tasks(&mut self) -> Vec<Way> {
        let Ok(all) = tools().map(|tools| tools.join("Tasks")) else {
            return Vec::new();
        };
        let homes = homes();
        let mut found = Vec::new();
        let mut folders = vec![(all.clone(), 0)];
        let mut left = MOST_LINES;
        while let Some((folder, depth)) = folders.pop() {
            for one in read::good(fs::read_dir(folder).into_iter().flatten()) {
                let Ok(kind) = one.file_type() else {
                    continue;
                };
                let path = one.path();
                if kind.is_dir() {
                    if depth < 8 {
                        folders.push((path, depth + 1));
                    }
                    continue;
                }
                if !kind.is_file() {
                    continue;
                }
                if left == 0 {
                    return found;
                }
                left -= 1;
                let bytes = bytes_of(&path);
                let task = read::task_in(&read::text_of(bytes.as_deref().unwrap_or_default()));
                let home = homes.get(&task.user).map_or("", String::as_str);
                let commands = task.commands.iter();
                let mut programs: Vec<String> =
                    commands.flat_map(|command| programs_of(command, home)).collect();
                if bytes.is_err() {
                    programs.push(path.to_string_lossy().into_owned());
                }
                let title = one.file_name().to_string_lossy().into_owned();
                let Some((known, version, place)) = self.by_command(&title, &programs) else {
                    continue;
                };
                let name = path.strip_prefix(&all).map_or(path.as_path(), |name| name);
                let what = What::Task {
                    name: format!(r"\{}", name.display()),
                    on: task.on,
                };
                let trace = trace(known, version, place, what);
                found.push(Way { trace, programs });
            }
        }
        found
    }

    /// Everything through which programs start: services, lines and folders for the start of Windows,
    /// and planned tasks.
    pub fn ways(&mut self) -> Vec<Way> {
        let mut found = self.services();
        found.extend(self.starts());
        found.extend(self.tasks());
        found
    }

    /// Single files in the places where downloads end up. False when there was too much of it.
    fn files(&mut self, found: &mut Vec<Trace>) -> bool {
        let start = Instant::now();
        let mut left = MOST_FILES;
        let mut folders = places();
        while let Some((folder, depth)) = folders.pop() {
            for one in read::good(fs::read_dir(folder).into_iter().flatten()) {
                if left == 0 || start.elapsed() > LONGEST {
                    return false;
                }
                let Ok(kind) = one.file_type() else {
                    continue;
                };
                let name = one.file_name().to_string_lossy().to_lowercase();
                if kind.is_dir() {
                    if depth > 0 && !LEFT_OUT.contains(&name.as_str()) {
                        folders.push((one.path(), depth - 1));
                    }
                } else if kind.is_file() && (name.ends_with(".exe") || name.ends_with(".msi")) {
                    left -= 1;
                    let path = one.path().to_string_lossy().into_owned();
                    if let Some(seen) = self.file(&path, false) {
                        found.push(trace(seen.known, seen.version, path, What::File));
                    }
                }
            }
        }
        true
    }
}

fn names_of(programs: &[String]) -> Vec<String> {
    let names = programs.iter().map(|program| read::file_name(program));
    names.map(str::to_owned).collect()
}

/// Where Windows notes whether a program may start with it.
fn approved(software: &str, list: &str) -> String {
    format!(r"{software}\{WINDOWS_NOW}\Explorer\StartupApproved\{list}")
}

pub fn root(everybody: bool) -> RegKey {
    match everybody {
        true => machine(),
        false => users(),
    }
}

/// What is in a small file, and nothing of a large one.
fn bytes_of(path: &Path) -> io::Result<Vec<u8>> {
    let file = fs::File::open(path)?;
    let mut bytes = Vec::new();
    if file.metadata()?.len() <= MOST_BYTES {
        file.take(MOST_BYTES).read_to_end(&mut bytes)?;
    }
    Ok(bytes)
}

/// False while nobody can read this file, or while it is only in the cloud: reading it would fetch it
/// from there.
fn can_read(path: &str, there: &fs::Metadata) -> bool {
    const ELSEWHERE: u32 = 0x1000 | 0x4_0000 | 0x40_0000;
    there.file_attributes() & ELSEWHERE == 0 && fs::File::open(path).is_ok()
}

fn is_of_windows(path: &str) -> bool {
    let windows = windows_folder().to_string_lossy().to_lowercase();
    path.to_lowercase().starts_with(&format!(r"{}\", windows.trim_end_matches('\\')))
}

fn place_of(path: &str) -> Option<Place> {
    let of_windows = windows_folder().to_string_lossy().to_lowercase();
    hints::place_of(path, |drive| !of_windows.starts_with(drive) && check::is_plugged_in(drive))
}

/// What a program is called that is in no list. None for a copy of this app.
pub fn title_of(path: &str) -> Option<String> {
    let (marks, _) = check::is_here(path).then(|| about(path)).flatten().unwrap_or_default();
    if list::is_this_app(&marks) {
        return None;
    }
    let name = marks.products.first().map_or_else(|| read::file_name(path), String::as_str);
    Some(name.chars().take(80).collect())
}

/// Recognizes a file. Only its name counts when nobody `can_read` it.
fn look_at(path: &str, can_read: bool, more: &[Added]) -> Option<Seen> {
    let mut marks = Marks {
        files: vec![read::file_name(path).to_owned()],
        ..Default::default()
    };
    let (about, version) = can_read.then(|| about(path)).flatten().unwrap_or_default();
    marks.makers.extend(about.makers);
    marks.products.extend(about.products);
    marks.files.extend(about.files);
    let known = list::tool_of(&marks).or_else(|| {
        if can_read {
            marks.makers.extend(signer(path));
        }
        list::tool_of(&marks).or_else(|| {
            if is_of_windows(path) {
                return None;
            }
            // The name alone is not enough for a tool that somebody has added.
            let added = can_read.then(|| list::added_of(&marks, more)).flatten();
            added.or_else(|| list::sounds_like_one(&marks))
        })
    })?;
    (!list::is_of_linux(&known, path)).then_some(Seen { known, version })
}

fn path_of(pid: u32) -> Option<String> {
    Opened::new(pid, PROCESS_QUERY_LIMITED_INFORMATION).ok()?.path()
}

/// Number, number of the parent, and file name of every running program.
fn running() -> Vec<(u32, u32, String)> {
    let mut found = Vec::new();
    let mut one = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    unsafe {
        let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return found;
        };
        let mut more = Process32FirstW(all, &mut one).is_ok();
        while more {
            let name = one.szExeFile.split(|c| *c == 0).next().unwrap_or_default();
            let name = String::from_utf16_lossy(name);
            found.push((one.th32ProcessID, one.th32ParentProcessID, name));
            more = Process32NextW(all, &mut one).is_ok();
        }
        CloseHandle(all).ok();
    }
    found
}

/// A running program, held so that its number cannot pass on to another one.
pub struct Opened(pub HANDLE);

impl Drop for Opened {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) }.ok();
    }
}

impl Opened {
    pub fn new(pid: u32, rights: PROCESS_ACCESS_RIGHTS) -> Result<Self, Error> {
        unsafe { OpenProcess(rights, false, pid) }.map(Self)
    }

    pub fn path(&self) -> Option<String> {
        let mut path = vec![0u16; 4096];
        let mut length = path.len() as u32;
        let text = PWSTR(path.as_mut_ptr());
        unsafe { QueryFullProcessImageNameW(self.0, PROCESS_NAME_WIN32, text, &mut length) }.ok()?;
        Some(String::from_utf16_lossy(path.get(..length as usize)?))
    }

    /// The whole line that started it.
    fn command(&self) -> Option<String> {
        #[link(name = "ntdll")]
        extern "system" {
            fn NtQueryInformationProcess(
                program: HANDLE,
                what: i32,
                into: *mut c_void,
                size: u32,
                needed: *mut u32,
            ) -> i32;
        }
        const COMMAND_LINE: i32 = 60;
        /// A command line has at most 32767 letters.
        const MOST: usize = 2 * 33_000;
        // The answer is the length of the text and where it begins, and then the text itself.
        let head = std::mem::size_of::<UNICODE_STRING>();
        let mut answer = vec![0u64; MOST / 8];
        let (into, size) = (answer.as_mut_ptr() as *mut c_void, MOST as u32);
        let mut needed = 0;
        let result = unsafe {
            NtQueryInformationProcess(self.0, COMMAND_LINE, into, size, &mut needed)
        };
        if result < 0 {
            return None;
        }
        let bytes: Vec<u8> = answer.iter().flat_map(|part| part.to_le_bytes()).collect();
        let length = u16::from_le_bytes([*bytes.first()?, *bytes.get(1)?]) as usize;
        let text = bytes.get(head..head + length)?;
        let letters = text.chunks_exact(2).map(|two| u16::from_le_bytes([two[0], two[1]]));
        Some(String::from_utf16_lossy(&letters.collect::<Vec<u16>>()))
    }
}

/// The folders in which to look for single files, and how deep.
fn places() -> Vec<(PathBuf, u32)> {
    let mut places = Vec::new();
    let data = folder("ProgramData", r"C:\ProgramData");
    for one in folders_in(&data).filter(|one| !is_called(one, &["microsoft"])) {
        places.push((one, 2));
    }
    places.push((data, 0));
    for (variable, usual) in [
        ("ProgramFiles", r"C:\Program Files"),
        ("ProgramFiles(x86)", r"C:\Program Files (x86)"),
    ] {
        places.push((folder(variable, usual), 1));
    }
    places.push((windows_folder().join("Temp"), 2));

    // The drive with Windows. Other drives are not searched.
    let drive = PathBuf::from(format!(r"{}\", folder("SystemDrive", "C:").display()));
    let known = ["windows", "windows.old", "users", "programdata"];
    for one in folders_in(&drive).filter(|one| !is_called(one, &known)) {
        if !is_called(&one, &["program files", "program files (x86)", "documents and settings"]) {
            places.push((one, 2));
        }
    }
    places.push((drive, 0));

    let mut homes: Vec<PathBuf> = profiles().into_iter().map(|(_, home)| home).collect();
    homes.push(folder("PUBLIC", r"C:\Users\Public"));
    for home in homes {
        let downloads = ["Downloads", "Desktop", "Documents"].map(|name| home.join(name));
        let cloud = folders_in(&home).filter(|one| name_of(one).starts_with("onedrive"));
        places.extend(cloud.map(|one| (one, 3)));
        places.push((home.join(r"AppData\Roaming"), 3));
        places.push((home.join(r"AppData\Local"), 3));
        // Programs that a web page has started. They stand deeper than others.
        places.push((home.join(r"AppData\Local\Apps\2.0"), 3));
        places.extend(downloads.map(|one| (one, 3)));
        places.push((home, 0));
    }
    places
}

fn folders_in(folder: &Path) -> impl Iterator<Item = PathBuf> {
    let all = read::good(fs::read_dir(folder).into_iter().flatten());
    all.filter(|one| one.file_type().map_or(false, |kind| kind.is_dir()))
        .map(|one| one.path())
        .filter(|one| !is_called(one, LEFT_OUT))
}

fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().to_lowercase()
}

fn is_called(path: &Path, names: &[&str]) -> bool {
    names.contains(&name_of(path).as_str())
}

/// When somebody came in through a tool for the last time. The tools write it down themselves.
/// Who it was stays here.
fn visits() -> BTreeMap<String, i64> {
    let mut visits = BTreeMap::new();
    let mut note = |tool: &str, time: Option<i64>| {
        if let Some(time) = time {
            let last: &mut i64 = visits.entry(tool.to_owned()).or_default();
            *last = time.max(*last);
        }
    };
    let data = folder("ProgramData", r"C:\ProgramData");
    let homes = profiles().into_iter().map(|(_, home)| home.join(r"AppData\Roaming"));
    for place in homes.chain([data]) {
        let anydesk = place.join("AnyDesk");
        note("anydesk", changed(&anydesk.join("connection_trace.txt")));
        // A version made for one company has a folder of its own in there.
        for one in folders_in(&anydesk).filter(|one| name_of(one).starts_with("ad_")) {
            note("anydesk", changed(&one.join("connection_trace.txt")));
        }
        note("teamviewer", changed(&place.join(r"TeamViewer\Connections_incoming.txt")));
    }
    for (variable, usual) in [
        ("ProgramFiles", r"C:\Program Files"),
        ("ProgramFiles(x86)", r"C:\Program Files (x86)"),
    ] {
        let list = folder(variable, usual).join(r"TeamViewer\Connections_incoming.txt");
        note("teamviewer", changed(&list));
    }
    let log = run(
        "wevtutil.exe",
        &[
            "qe",
            "Microsoft-Windows-TerminalServices-LocalSessionManager/Operational",
            "/q:*[System[(EventID=21 or EventID=25)]]",
            "/c:300",
            "/rd:true",
            "/f:xml",
        ],
    );
    match log {
        Ok(log) => note(REMOTE_DESKTOP, read::last_visit_in(&String::from_utf8_lossy(&log))),
        Err(err) => log::info!("Windows has no log of its remote desktop: {err}"),
    }
    visits
}

fn changed(path: &Path) -> Option<i64> {
    let there = fs::metadata(path).ok().filter(|there| there.len() > 0)?;
    let since = there.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(since.as_secs()).ok()
}

/// The three ways that Windows brings along, by name: `on`, `off`, or `none` where this Windows
/// does not have it.
pub fn windows_ways() -> BTreeMap<String, String> {
    let setting = |key: &str, value: &str| number(&machine().open_subkey(key).ok()?, value);
    let edition = machine()
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .map(|key| text(&key, "EditionID"))
        .unwrap_or_default();
    // A rule for the whole company wins over the switch.
    let rule = setting(r"SOFTWARE\Policies\Microsoft\Windows NT\Terminal Services", DESKTOP_VALUE);
    let desktop = match rule.or_else(|| setting(DESKTOP_KEY, DESKTOP_VALUE)) {
        // Windows Home can only go to other computers.
        _ if edition.starts_with("Core") => "none",
        Some(0) => "on",
        _ => "off",
    };
    let assistance = match setting(ASSISTANCE_KEY, ASSISTANCE_VALUE) {
        Some(0) => "off",
        Some(_) => "on",
        None => "none",
    };
    let quick = if has_quick_assist() { "on" } else { "none" };
    [
        (REMOTE_DESKTOP, desktop),
        (REMOTE_ASSISTANCE, assistance),
        (QUICK_ASSIST, quick),
    ]
    .into_iter()
    .map(|(way, state)| (way.to_owned(), state.to_owned()))
    .collect()
}

/// Newer versions of Windows have it as an app from the store.
fn has_quick_assist() -> bool {
    let apps = format!(r"SOFTWARE\{WINDOWS_NOW}\Appx\AppxAllUserStore\Applications");
    let as_app = machine().open_subkey(apps).map_or(false, |apps| {
        let mut names = read::good(apps.enum_keys());
        names.any(|name| name.starts_with("MicrosoftCorporationII.QuickAssist_"))
    });
    as_app || tools().map_or(false, |tools| tools.join(QUICK_ASSIST_FILE).exists())
}

/// What a whole search of this computer has found.
pub struct Look {
    pub traces: Vec<Trace>,
    pub visits: BTreeMap<String, i64>,
    /// False when not every folder had its turn.
    pub whole: bool,
}

/// Lets this thread wait for everything else that the computer has to do, for good.
pub fn step_back() {
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) }.ok();
}

/// Searches everywhere, also for the tools that the administrators have added. It takes up to some
/// minutes, so it needs a thread of its own.
pub fn everywhere(more: Vec<Added>) -> Look {
    step_back();
    let mut eyes = Eyes::new(more);
    let mut traces = eyes.installed();
    let ways = eyes.ways().into_iter().map(|way| way.trace);
    traces.extend(ways.filter(|trace| !trace.tool.is_empty()));
    let whole = eyes.files(&mut traces);
    Look {
        traces,
        visits: visits(),
        whole,
    }
}
