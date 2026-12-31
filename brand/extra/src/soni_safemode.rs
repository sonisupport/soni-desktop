//! "Restart in safe mode", ordered by an administrator during a visit. In safe mode Windows
//! starts with only its most basic parts, for repairs when something blocks everything else.
//!
//! Nobody gets stuck there. The safe start is set for the next start only, so each further one is
//! a normal start. Without a visit for a quarter of an hour the service restarts the computer by
//! itself. And the next normal start takes everything back: the start entry, the place of this
//! program among the services of safe mode, and the pause of the drive encryption.

use std::time::Duration;

/// The visitor's app sends this word.
pub const ORDER: &str = "safe-mode";

/// So long without a visit, then the computer goes back to normal Windows.
const WITHOUT_VISIT: Duration = Duration::from_secs(15 * 60);

/// `now` and `visit` count from the start of Windows. A visit in the future is from an earlier start.
fn is_left_alone(now: Duration, visit: Option<Duration>) -> bool {
    let last = visit.filter(|visit| *visit <= now).unwrap_or_default();
    now.saturating_sub(last) >= WITHOUT_VISIT
}

/// The number of a start entry, like `{8-4-4-4-12}`.
fn is_entry(text: &str) -> bool {
    let inner = text.strip_prefix('{').and_then(|text| text.strip_suffix('}'));
    inner.map_or(false, |inner| {
        inner.split('-').map(str::len).eq([8, 4, 4, 4, 12])
            && inner.chars().all(|c| c == '-' || c.is_ascii_hexdigit())
    })
}

/// Finds the number in what `bcdedit` says. The words around it are in the language of Windows.
fn entry_in(text: &str) -> Option<String> {
    text.match_indices('{')
        .filter_map(|(at, _)| text.get(at..at + 38))
        .find(|part| is_entry(part))
        .map(str::to_owned)
}

#[cfg(windows)]
pub use here::{go, guard, visited};

#[cfg(windows)]
mod here {
    use super::*;
    use hbb_common::{bail, config::Config, log, timeout, tokio, ResultType};
    use serde_json::{json, Value};
    use std::{os::windows::process::CommandExt, path::PathBuf, process::Command};
    use windows::Win32::{
        System::SystemInformation::{GetSystemDirectoryW, GetTickCount64},
        UI::WindowsAndMessaging::{GetSystemMetrics, SM_CLEANBOOT},
    };
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};

    /// Windows starts only the services in this list when it starts in safe mode with networking.
    const SERVICES: &str = "SYSTEM\\CurrentControlSet\\Control\\SafeBoot\\Network";
    /// The names in our note. It is there from the order until everything is taken back.
    const ENTRY: &str = "Entry";
    const PAUSED: &str = "Paused";
    const VISIT: &str = "Visit";

    const LOOK: Duration = Duration::from_secs(10);
    /// The console has so many milliseconds to answer.
    const WAIT: u64 = 10_000;
    const NO_CONSOLE: &str = "The console did not answer, so nothing was changed. Try again in a \
                              minute.";
    const NOT_READY: &str = "This computer could not get ready for safe mode, so nothing was \
                             changed.";

    fn is_safe_mode() -> bool {
        unsafe { GetSystemMetrics(SM_CLEANBOOT) != 0 }
    }

    fn uptime() -> Duration {
        Duration::from_millis(unsafe { GetTickCount64() })
    }

    /// Only the system and administrators can write there.
    fn place_of_note() -> String {
        format!("SOFTWARE\\{}\\SafeMode", crate::get_app_name())
    }

    /// Our own line in the list of services.
    fn service() -> String {
        format!("{SERVICES}\\{}", crate::get_app_name())
    }

    fn note() -> Option<RegKey> {
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(place_of_note(), winreg::enums::KEY_ALL_ACCESS)
            .ok()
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

    /// One of Windows' own tools, without a window.
    fn tool(name: &str, words: &[&str]) -> ResultType<Command> {
        let mut tool = Command::new(tools()?.join(name));
        tool.args(words)
            .creation_flags(winapi::um::winbase::CREATE_NO_WINDOW);
        Ok(tool)
    }

    fn run(name: &str, words: &[&str]) -> ResultType<String> {
        let said = tool(name, words)?.output()?;
        let text = String::from_utf8_lossy(&said.stdout).trim().to_owned();
        if !said.status.success() {
            bail!("{name} {}: {:?} {text}", words.join(" "), said.status.code());
        }
        Ok(text)
    }

    /// The drive with Windows, like `C:`.
    fn drive() -> ResultType<String> {
        let folder = tools()?;
        match folder.to_str().and_then(|folder| folder.get(..2)) {
            Some(drive) if drive.ends_with(':') => Ok(drive.to_owned()),
            _ => bail!("the drive of Windows is not known"),
        }
    }

    /// True while BitLocker looks after the drive. After another start than usual it would ask
    /// for its recovery key.
    fn is_guarded(drive: &str) -> ResultType<bool> {
        if !tools()?.join("manage-bde.exe").exists() {
            return Ok(false);
        }
        let mut tool = tool("manage-bde.exe", &["-status", drive, "-protectionaserrorlevel"])?;
        Ok(tool.output()?.status.code() == Some(0))
    }

    /// Only an administrator may do it. The console knows who the visitor is, and writes it down.
    async fn ask(visit: i32) -> ResultType<()> {
        let server = crate::common::get_api_server(
            Config::get_option("api-server"),
            Config::get_option("custom-rendezvous-server"),
        );
        let question = json!({
            "id": Config::get_id(),
            "uuid": crate::encode64(hbb_common::get_uuid()),
            "conn": visit,
        });
        let url = format!("{server}/api/safe-mode");
        let answer = match timeout(WAIT, crate::post_request(url, question.to_string(), "")).await {
            Ok(Ok(answer)) => serde_json::from_str::<Value>(&answer).unwrap_or_default(),
            Ok(Err(err)) => {
                log::warn!("the console was not reached for safe mode: {err}");
                bail!(NO_CONSOLE)
            }
            Err(_) => bail!(NO_CONSOLE),
        };
        match answer["error"].as_str() {
            Some(why) => bail!("{why}"),
            None if answer["ok"] == true => Ok(()),
            None => bail!(NO_CONSOLE),
        }
    }

    /// Sets everything for one safe start.
    fn prepare() -> ResultType<()> {
        let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
        let note = machine.create_subkey(place_of_note())?.0;
        note.delete_value(VISIT).ok();
        machine
            .create_subkey(service())?
            .0
            .set_value("", &"Service")?;

        let drive = drive()?;
        if note.get_value::<String, _>(PAUSED).is_ok() || is_guarded(&drive)? {
            // Written down first, so that the pause ends in any case. It is good for two starts:
            // the safe one, and the one back to normal Windows.
            note.set_value(PAUSED, &drive)?;
            run("manage-bde.exe", &["-protectors", "-disable", &drive, "-RebootCount", "2"])?;
            if is_guarded(&drive)? {
                bail!("the drive encryption did not pause");
            }
        }

        let entry = match entry_of(&note) {
            // Ordered a second time, from safe mode.
            Some(entry) if run("bcdedit.exe", &["/enum", &entry]).is_ok() => entry,
            _ => {
                let name = "Soni Desktop, safe mode";
                let said = run("bcdedit.exe", &["/copy", "{current}", "/d", name])?;
                let Some(entry) = entry_in(&said) else {
                    bail!("the copy of the start entry has no number: {said}");
                };
                note.set_value(ENTRY, &entry)?;
                entry
            }
        };
        run("bcdedit.exe", &["/set", &entry, "safeboot", "network"])?;
        // Not in the list that Windows shows when it starts. It may not be in there anyway.
        run("bcdedit.exe", &["/displayorder", &entry, "/remove"]).ok();
        run("bcdedit.exe", &["/bootsequence", &entry])?;
        Ok(())
    }

    fn entry_of(note: &RegKey) -> Option<String> {
        note.get_value(ENTRY).ok().filter(|entry: &String| is_entry(entry))
    }

    /// Takes everything back. What does not work now is tried again at the next start.
    fn take_back() {
        let Some(note) = note() else {
            return;
        };
        let entry = entry_of(&note);
        if let Some(entry) = &entry {
            // Still there when the computer did not restart after all.
            run("bcdedit.exe", &["/bootsequence", entry, "/remove"]).ok();
        }
        if is_safe_mode() {
            // Everything else is in use. The next normal start does it.
            return;
        }
        let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
        let mut done = true;
        let mut check = |what: &str, result: ResultType<()>| {
            if let Err(err) = result {
                log::warn!("{what}: {err}");
                done = false;
            }
        };
        if let Some(entry) = entry.filter(|entry| run("bcdedit.exe", &["/enum", entry]).is_ok()) {
            let gone = run("bcdedit.exe", &["/delete", &entry, "/cleanup"]);
            check("the start entry", gone.map(|_| ()));
        }
        let service = service();
        if machine.open_subkey(&service).is_ok() {
            let gone = machine.delete_subkey_all(&service);
            check("the list of services", gone.map_err(Into::into));
        }
        if let Ok(drive) = note.get_value::<String, _>(PAUSED) {
            let on = run("manage-bde.exe", &["-protectors", "-enable", &drive]);
            check("the drive encryption", on.map(|_| ()));
        }
        if done {
            machine.delete_subkey_all(place_of_note()).ok();
            log::info!("Everything for the safe start is taken back");
        }
    }

    /// Restarts this computer in safe mode. When it does not work, the visitor reads why.
    pub async fn go(visit: i32) -> ResultType<()> {
        ask(visit).await?;
        let ready = tokio::task::spawn_blocking(|| {
            let ready = prepare();
            if ready.is_err() {
                take_back();
            }
            ready
        });
        match ready.await {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                log::error!("not ready for safe mode: {err}");
                bail!(NOT_READY)
            }
            Err(err) => {
                log::error!("not ready for safe mode: {err}");
                bail!(NOT_READY)
            }
        }
        log::info!("Restarting in safe mode, asked by an administrator");
        if let Err(err) = restart() {
            log::error!("Failed to restart: {err}");
            tokio::task::spawn_blocking(take_back).await.ok();
            bail!("Windows did not restart, so nothing was changed.");
        }
        Ok(())
    }

    fn restart() -> ResultType<String> {
        run("shutdown.exe", &["/r", "/f", "/t", "0"])
    }

    /// Runs with the service. After a normal start it takes everything back. In safe mode it
    /// restarts the computer as soon as it was left alone for long enough.
    pub fn guard() {
        std::thread::spawn(|| {
            if note().is_none() {
                return;
            }
            if !is_safe_mode() {
                take_back();
                return;
            }
            log::info!("Windows runs in safe mode, because an administrator asked for it");
            loop {
                std::thread::sleep(LOOK);
                let visit = note().and_then(|note| note.get_value::<u64, _>(VISIT).ok());
                if is_left_alone(uptime(), visit.map(Duration::from_secs)) {
                    log::info!("Nobody is here any more, back to normal Windows");
                    if let Err(err) = restart() {
                        log::error!("Failed to restart: {err}");
                    }
                    std::thread::sleep(Duration::from_secs(60));
                }
            }
        });
    }

    /// Called every few seconds by the part of the app that has the visits: somebody is still here.
    pub fn visited() {
        if !is_safe_mode() || crate::server::AUTHED_CONNS.lock().map_or(true, |all| all.is_empty())
        {
            return;
        }
        if let Some(note) = note() {
            note.set_value(VISIT, &uptime().as_secs()).ok();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NUMBER: &str = "{5189b25c-5558-4bf2-bca4-289b11bd29e2}";

    #[test]
    fn soni_safemode_finds_the_number_in_every_language() {
        for text in [
            format!("The entry was successfully copied to {NUMBER}."),
            format!("La entrada se copió correctamente en {NUMBER}."),
            format!("{{current}} → {{x}} {NUMBER}\r\n"),
        ] {
            assert_eq!(entry_in(&text).as_deref(), Some(NUMBER), "{text}");
        }
        for text in ["", "{", "{current}", "Access is denied.", &NUMBER[..37], "{é}"] {
            assert_eq!(entry_in(text), None, "{text}");
        }
    }

    #[test]
    fn soni_safemode_takes_nothing_else_for_a_number() {
        assert!(is_entry(NUMBER));
        for text in [
            "{default}",
            "5189b25c-5558-4bf2-bca4-289b11bd29e2",
            "{5189b25c-5558-4bf2-bca4-289b11bd29e2} /delete",
            "{5189b25c-5558-4bf2-bca4-289b11bd29eg}",
            "{5189b25c55584bf2bca4289b11bd29e2----}",
        ] {
            assert!(!is_entry(text), "{text}");
        }
    }

    #[test]
    fn soni_safemode_ends_after_a_while_without_a_visit() {
        let at = |minutes: u64| Duration::from_secs(minutes * 60);
        // Nobody came.
        assert!(!is_left_alone(at(14), None));
        assert!(is_left_alone(at(15), None));
        // Somebody is or was here.
        assert!(!is_left_alone(at(40), Some(at(40))));
        assert!(!is_left_alone(at(40), Some(at(26))));
        assert!(is_left_alone(at(40), Some(at(25))));
        // A visit before the restart does not count.
        assert!(is_left_alone(at(15), Some(at(500))));
        assert!(!is_left_alone(at(3), Some(at(500))));
    }
}
