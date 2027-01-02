//! Turns a remote access tool off: its services, everything that starts it, and what runs of it.
//! And puts everything back as it was. Each change is written down before it is made, and
//! nothing is ever deleted, so the tool keeps its settings.

use super::{
    finds::What,
    look::{self, machine, root, run, users, Opened, Program, Way},
    read,
};
use hbb_common::{bail, log, ResultType};
use serde_derive::{Deserialize, Serialize};
use std::{
    io::{self, ErrorKind},
    time::{Duration, Instant},
};
use windows::{
    core::{Error, HSTRING, PCWSTR},
    Win32::{
        Foundation::{
            ERROR_INVALID_PARAMETER, ERROR_SERVICE_ALREADY_RUNNING, ERROR_SERVICE_DOES_NOT_EXIST,
            ERROR_SERVICE_NOT_ACTIVE, WAIT_OBJECT_0, WIN32_ERROR,
        },
        System::{
            RemoteDesktop::{WTSGetActiveConsoleSessionId, WTSSendMessageW},
            Services::{
                ChangeServiceConfig2W, ChangeServiceConfigW, CloseServiceHandle, ControlService,
                OpenSCManagerW, OpenServiceW, QueryServiceStatus, StartServiceW,
                ENUM_SERVICE_TYPE, SC_HANDLE, SC_MANAGER_CONNECT, SERVICE_AUTO_START,
                SERVICE_CHANGE_CONFIG, SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
                SERVICE_CONTROL_STOP, SERVICE_DELAYED_AUTO_START_INFO, SERVICE_DEMAND_START,
                SERVICE_DISABLED, SERVICE_ERROR, SERVICE_NO_CHANGE, SERVICE_QUERY_STATUS,
                SERVICE_START, SERVICE_START_TYPE, SERVICE_STATUS, SERVICE_STOP, SERVICE_STOPPED,
            },
            SystemInformation::GetSystemTimeAsFileTime,
            Threading::{
                TerminateProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION,
                PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
            },
        },
        UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK, MESSAGEBOX_RESULT},
    },
};
use winreg::{enums::RegType, RegValue};

/// So long a service may take to stop.
const STOPS: Duration = Duration::from_secs(15);
/// And a program that is on its way out already.
const ENDS: Duration = Duration::from_secs(5);

/// One change on this computer, with all that it takes to undo it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    Service {
        name: String,
        start: u32,
        delayed: bool,
    },
    Start {
        everybody: bool,
        note: String,
        name: String,
        /// Windows' note before the change, if there was one.
        was: Option<String>,
    },
    Task {
        name: String,
    },
    /// One of Windows' own switches.
    Setting {
        key: String,
        value: String,
        was: Option<u32>,
        off: u32,
    },
}

impl Step {
    /// True when both are about the same thing, whatever state it was in.
    pub fn is_about(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Service { name: a, .. }, Self::Service { name: b, .. })
            | (Self::Task { name: a }, Self::Task { name: b }) => a.eq_ignore_ascii_case(b),
            (
                Self::Start { note: a, name: x, .. },
                Self::Start { note: b, name: y, .. },
            )
            | (
                Self::Setting { key: a, value: x, .. },
                Self::Setting { key: b, value: y, .. },
            ) => a == b && x == y,
            _ => false,
        }
    }

    /// True when this is what was switched off here.
    pub fn is_of(&self, what: &What) -> bool {
        match (self, what) {
            (Self::Service { name: a, .. }, What::Service { name: b, .. })
            | (Self::Task { name: a }, What::Task { name: b, .. }) => a.eq_ignore_ascii_case(b),
            (Self::Start { note: a, name: x, .. }, What::Start { note: b, name: y, .. }) => {
                a == b && x == y
            }
            _ => false,
        }
    }

    /// The number of the person to whom this belongs, when it is not about everybody.
    pub fn person(&self) -> Option<&str> {
        match self {
            Self::Start {
                everybody: false,
                note,
                ..
            } => note.split('\\').next(),
            _ => None,
        }
    }

    /// True when it was taken off this computer. Then there is nothing to put back any more.
    pub fn is_gone(&self) -> bool {
        match self {
            Self::Service { name, .. } => matches!(start_of(name), Ok(None)),
            Self::Task { name } => look::is_task_gone(name),
            _ => false,
        }
    }

    /// What is still on. `ways` is everything through which programs start on this computer.
    pub fn open(tool: &str, ways: &[Way]) -> Vec<Self> {
        let switch = |key: &str, value: &str, off: u32| {
            let now = machine().open_subkey(key).and_then(|key| key.get_value(value)).ok();
            let step = Self::Setting {
                key: key.to_owned(),
                value: value.to_owned(),
                was: now,
                off,
            };
            (now != Some(off)).then_some(step).into_iter().collect()
        };
        match tool {
            look::REMOTE_DESKTOP => switch(look::DESKTOP_KEY, look::DESKTOP_VALUE, 1),
            look::REMOTE_ASSISTANCE => switch(look::ASSISTANCE_KEY, look::ASSISTANCE_VALUE, 0),
            // What has no name is none of these tools.
            "" => Vec::new(),
            _ => ways
                .iter()
                .filter(|way| way.trace.tool == tool)
                .filter_map(|way| Self::close(&way.trace.what))
                .collect(),
        }
    }

    fn close(what: &What) -> Option<Self> {
        match what {
            What::Service { name, .. } => {
                let (start, delayed) = start_of(name).ok().flatten()?;
                (start != SERVICE_DISABLED.0).then(|| Self::Service {
                    name: name.clone(),
                    start,
                    delayed,
                })
            }
            What::Start {
                everybody,
                note,
                name,
                on: true,
            } if !note.is_empty() => {
                let was = match look::note_of(*everybody, note, name) {
                    Ok(was) => Some(read::to_hex(&was)),
                    Err(err) if err.kind() == ErrorKind::NotFound => None,
                    // Nobody could put that back, so it stays as it is.
                    Err(_) => return None,
                };
                Some(Self::Start {
                    everybody: *everybody,
                    note: note.clone(),
                    name: name.clone(),
                    was,
                })
            }
            What::Task { name, on: true } => Some(Self::Task { name: name.clone() }),
            _ => None,
        }
    }

    pub fn make(&self) -> ResultType<()> {
        match self {
            Self::Service { name, .. } => {
                let service = Service::open(name, SERVICE_CHANGE_CONFIG)?;
                service.set(SERVICE_DISABLED)?;
                stop(name)
            }
            Self::Start {
                everybody,
                note,
                name,
                ..
            } => {
                let time = unsafe { GetSystemTimeAsFileTime() };
                let time = (time.dwHighDateTime as u64) << 32 | time.dwLowDateTime as u64;
                write_note(*everybody, note, name, read::switched_off(time))
            }
            Self::Task { name } => {
                run("schtasks.exe", &["/Change", "/TN", name, "/DISABLE"]).map(|_| ())
            }
            Self::Setting {
                key, value, off, ..
            } => {
                let (key, _) = machine().create_subkey(key)?;
                Ok(key.set_value(value, off)?)
            }
        }
    }

    pub fn undo(&self) -> ResultType<()> {
        match self {
            Self::Service {
                name,
                start,
                delayed,
            } => {
                let Some((now, _)) = start_of(name)? else {
                    // It was uninstalled in the meantime.
                    return Ok(());
                };
                let start = SERVICE_START_TYPE(*start);
                let delayed = *delayed && start == SERVICE_AUTO_START;
                if now != start.0 {
                    Service::open(name, SERVICE_CHANGE_CONFIG)?.set(start)?;
                }
                // Windows can forget this part while a service is switched off.
                if start_of(name)?.map_or(false, |(_, now)| now != delayed) {
                    Service::open(name, SERVICE_CHANGE_CONFIG)?.set_delayed(delayed)?;
                }
                if start == SERVICE_AUTO_START {
                    // It starts with Windows again, whether this works right now or not.
                    if let Err(err) = start_service(name) {
                        log::info!("The service {name} did not start right away: {err}");
                    }
                }
                Ok(())
            }
            Self::Start {
                everybody,
                note,
                name,
                was,
            } => {
                if !everybody && !is_signed_in(note)? {
                    // This person is gone for good.
                    return Ok(());
                }
                match look::note_of(*everybody, note, name) {
                    Ok(now) if !read::may_start(&now) => {}
                    // Somebody has switched it on by hand.
                    Ok(_) => return Ok(()),
                    Err(err) if err.kind() == ErrorKind::NotFound => return Ok(()),
                    // Or has put something else there.
                    Err(err) if err.raw_os_error() == Some(look::TOO_LONG) => return Ok(()),
                    Err(err) => return Err(err.into()),
                }
                // A note for "on" has no time in it.
                let on = [vec![2], vec![0; 11]].concat();
                let was = was.as_deref().and_then(read::from_hex).unwrap_or(on);
                write_note(*everybody, note, name, was)
            }
            Self::Task { name } => {
                match run("schtasks.exe", &["/Change", "/TN", name, "/ENABLE"]) {
                    Err(err) if !look::is_task_gone(name) => Err(err),
                    // Done, or somebody has taken the task off this computer.
                    _ => Ok(()),
                }
            }
            Self::Setting {
                key, value, was, ..
            } => {
                let (key, _) = machine().create_subkey(key)?;
                match was {
                    Some(was) => key.set_value(value, was)?,
                    None if key.get_raw_value(value).is_ok() => key.delete_value(value)?,
                    None => {}
                }
                Ok(())
            }
        }
    }
}

/// The notes of a person can only be changed while this person is signed in. False when there is
/// no such person any more. `note` begins with the person's number.
fn is_signed_in(note: &str) -> ResultType<bool> {
    let person = note.split('\\').next().unwrap_or_default();
    if users().open_subkey(person).is_ok() {
        return Ok(true);
    }
    match machine().open_subkey(format!(r"{}\{person}", look::PROFILES)) {
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(false),
        _ => bail!("this person is not signed in"),
    }
}

/// The registry of somebody who is not signed in. It is open as long as this is there.
pub struct Person(String);

impl Person {
    pub fn open(number: &str) -> ResultType<Self> {
        let folder = look::profiles().into_iter().find(|(known, _)| known == number);
        let Some((_, folder)) = folder else {
            bail!("this person has no folder here");
        };
        let place = format!(r"HKU\{number}");
        let file = folder.join("NTUSER.DAT").to_string_lossy().into_owned();
        run("reg.exe", &["load", &place, &file])?;
        Ok(Self(place))
    }
}

impl Drop for Person {
    fn drop(&mut self) {
        // Right after a change, Windows sometimes needs a moment.
        for _ in 0..10 {
            if run("reg.exe", &["unload", &self.0]).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        log::warn!("The registry of a person stays open until Windows starts again");
    }
}

fn write_note(everybody: bool, note: &str, name: &str, bytes: Vec<u8>) -> ResultType<()> {
    let (notes, _) = root(everybody).create_subkey(note)?;
    let value = RegValue {
        bytes,
        vtype: RegType::REG_BINARY,
    };
    Ok(notes.set_raw_value(name, &value)?)
}

/// How a service starts, and whether it waits a little after the start of Windows. None when there
/// is no such service any more.
fn start_of(name: &str) -> ResultType<Option<(u32, bool)>> {
    let ask = || -> io::Result<(u32, bool)> {
        let key = machine().open_subkey(format!(r"SYSTEM\CurrentControlSet\Services\{name}"))?;
        let delayed = key.get_value::<u32, _>("DelayedAutostart").unwrap_or_default();
        Ok((key.get_value("Start")?, delayed != 0))
    };
    match ask() {
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(None),
        start => Ok(Some(start?)),
    }
}

struct Service(SC_HANDLE);

impl Drop for Service {
    fn drop(&mut self) {
        unsafe { CloseServiceHandle(self.0) }.ok();
    }
}

impl Service {
    fn open(name: &str, rights: u32) -> Result<Self, Error> {
        unsafe {
            let all = Self(OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT)?);
            Ok(Self(OpenServiceW(all.0, &HSTRING::from(name), rights)?))
        }
    }

    /// Changes how it starts, and leaves everything else as it is.
    fn set(&self, start: SERVICE_START_TYPE) -> Result<(), Error> {
        let same = PCWSTR::null();
        unsafe {
            ChangeServiceConfigW(
                self.0,
                ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE),
                start,
                SERVICE_ERROR(SERVICE_NO_CHANGE),
                same,
                same,
                None,
                same,
                same,
                same,
                same,
            )
        }
    }

    fn set_delayed(&self, delayed: bool) -> Result<(), Error> {
        let info = SERVICE_DELAYED_AUTO_START_INFO {
            fDelayedAutostart: delayed.into(),
        };
        let info = &info as *const _ as *const _;
        let what = SERVICE_CONFIG_DELAYED_AUTO_START_INFO;
        unsafe { ChangeServiceConfig2W(self.0, what, Some(info)) }
    }
}

fn is(err: &Error, code: WIN32_ERROR) -> bool {
    err.code() == code.to_hresult()
}

fn stop(name: &str) -> ResultType<()> {
    let service = Service::open(name, SERVICE_STOP | SERVICE_QUERY_STATUS)?;
    let mut state = SERVICE_STATUS::default();
    let start = Instant::now();
    match unsafe { ControlService(service.0, SERVICE_CONTROL_STOP, &mut state) } {
        Err(err) if is(&err, ERROR_SERVICE_NOT_ACTIVE) => return Ok(()),
        // Some do not listen. The program behind it is closed right after this.
        Err(err) => {
            log::info!("The service {name} does not stop by itself: {err}");
            return Ok(());
        }
        Ok(()) => {}
    }
    while state.dwCurrentState != SERVICE_STOPPED && start.elapsed() < STOPS {
        std::thread::sleep(Duration::from_millis(250));
        unsafe { QueryServiceStatus(service.0, &mut state) }?;
    }
    Ok(())
}

fn start_service(name: &str) -> ResultType<()> {
    let service = match Service::open(name, SERVICE_START) {
        Err(err) if is(&err, ERROR_SERVICE_DOES_NOT_EXIST) => return Ok(()),
        service => service?,
    };
    match unsafe { StartServiceW(service.0, None) } {
        Err(err) if !is(&err, ERROR_SERVICE_ALREADY_RUNNING) => Err(err.into()),
        _ => Ok(()),
    }
}

/// For an emergency: the services behind these steps run again until the next `make`.
pub fn let_run(steps: &[Step]) {
    for step in steps {
        let Step::Service { name, .. } = step else {
            continue;
        };
        let start = || -> ResultType<()> {
            Service::open(name, SERVICE_CHANGE_CONFIG)?.set(SERVICE_DEMAND_START)?;
            start_service(name)
        };
        if let Err(err) = start() {
            log::warn!("The service {name} did not start again: {err}");
        }
    }
}

/// Ends a running program. False when it was gone already, or goes by itself.
pub fn end(program: &Program) -> ResultType<bool> {
    let rights = PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
    let opened = match Opened::new(program.pid, rights) {
        Err(err) if is(&err, ERROR_INVALID_PARAMETER) => return Ok(false),
        opened => opened?,
    };
    // Its number may belong to another program by now.
    if opened.path().unwrap_or_default() != program.trace.place {
        return Ok(false);
    }
    if let Err(err) = unsafe { TerminateProcess(opened.0, 1) } {
        // Windows also says "access denied" when a program is ending right now, like the one
        // behind a service that has just stopped.
        let state = unsafe { WaitForSingleObject(opened.0, ENDS.as_millis() as u32) };
        return if state == WAIT_OBJECT_0 { Ok(false) } else { Err(err.into()) };
    }
    Ok(true)
}

/// Shows a small message to whoever sits at this computer. It goes away by itself.
pub fn say(text: &str) -> ResultType<()> {
    const NOBODY: u32 = u32::MAX;
    const SECONDS: u32 = 60;
    let title = HSTRING::from("Soni Desktop");
    let text = HSTRING::from(text);
    let bytes = |text: &HSTRING| (text.len() * 2) as u32;
    let session = unsafe { WTSGetActiveConsoleSessionId() };
    if session == NOBODY {
        bail!("nobody is there");
    }
    let mut answer = MESSAGEBOX_RESULT::default();
    unsafe {
        WTSSendMessageW(
            None,
            session,
            &title,
            bytes(&title),
            &text,
            bytes(&text),
            MB_OK | MB_ICONINFORMATION,
            SECONDS,
            &mut answer,
            false,
        )
    }?;
    Ok(())
}
