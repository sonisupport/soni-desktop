//! The printer itself: made when somebody may print, and gone without a trace afterwards.
//!
//! It uses the driver "Microsoft Print To PDF", which is a part of Windows. The printers that
//! are already there stay as they are, and so does the default printer.

use super::NAME;
use hbb_common::{
    bail, log, rand,
    tokio::{
        self,
        io::AsyncReadExt,
        net::windows::named_pipe::{NamedPipeServer, ServerOptions},
        sync::oneshot,
        time::timeout,
    },
    ResultType,
};
use std::{
    ffi::c_void,
    io,
    mem::size_of,
    os::windows::process::CommandExt,
    process::Command,
    ptr::null_mut,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Once,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows::{
    core::{w, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{
            CloseHandle, LocalFree, ERROR_UNKNOWN_PRINTER_DRIVER, HANDLE, HLOCAL, LPARAM, WPARAM,
        },
        Graphics::Printing::{
            AddPrinterW, ClosePrinter, DeletePrinter, EnumPortsW, EnumPrintersW,
            GetDefaultPrinterW, OpenPrinterW, SetPrinterW, XcvDataW, PORT_INFO_1W,
            PRINTER_ACCESS_RIGHTS, PRINTER_ALL_ACCESS, PRINTER_ATTRIBUTE_LOCAL,
            PRINTER_CONTROL_PURGE, PRINTER_DEFAULTSW, PRINTER_ENUM_LOCAL, PRINTER_HANDLE,
            PRINTER_INFO_2W, SERVER_ACCESS_ADMINISTER,
        },
        Security::{
            Authorization::{
                ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
            },
            GetTokenInformation, ImpersonateLoggedOnUser, RevertToSelf, TokenUser,
            PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_USER,
        },
        System::RemoteDesktop::WTSQueryUserToken,
        UI::WindowsAndMessaging::{
            SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
        },
    },
};
use winreg::{
    enums::{HKEY_LOCAL_MACHINE, HKEY_USERS, KEY_READ, KEY_WRITE},
    RegKey,
};

const DRIVER: &str = "Microsoft Print To PDF";
/// The part of Windows that brings this driver. It is on unless somebody has switched it off.
const PART: &str = "Printing-PrintToPDFServices-Features";
/// Our printers are known by their port. Nothing with another port is ever touched.
const PORT: &str = r"\\.\pipe\soni-desktop-printer-";
/// Programs that Windows shuts in: those of the Microsoft Store, and those that may do nothing
/// but print.
const SHUT_IN: [&str; 2] = [
    "AC",
    "S-1-15-3-1024-4044835139-2658482041-3127973164-329287231-3865880861-1938685643-461067658-1087000422",
];
/// The print service of the newer versions of Windows.
const PRINT_SERVICE: &str =
    "S-1-5-99-216390572-1995538116-3857911515-2404958512-2623887229";
/// The default printers of the people here are written down in this place as long as our printer
/// is there. So the next start can put them back when the program was stopped the hard way.
const NOTES: &str = r"SOFTWARE\Soni Desktop Printer";
/// Unless this is 1, Windows makes the printer that was used last the default printer.
const MODE: &str = "LegacyDefaultPrinterMode";
/// Stands behind the person in our notes, with what MODE was before. Empty: it was not there.
const MODE_NOTE: &str = " mode";
/// A program may take our printer as the default one for a moment, only to print on it. After
/// this time the one from before comes back.
const PATIENCE: Duration = Duration::from_secs(10);
/// A document of this size or more is not taken.
pub const MOST: usize = 200 * 1024 * 1024;
/// A document that brings nothing for so long is dropped.
const SILENT: Duration = Duration::from_secs(600);
/// Windows needs a moment until a printer or a port is really gone.
const MOMENT: Duration = Duration::from_secs(5);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Who was at work here when it began, and what was printed.
pub type Document = (Option<i32>, Vec<u8>);

pub struct Printer {
    port: String,
    user: String,
    /// The default printer of the person who is signed in here.
    before: Option<String>,
    /// Since when ours is in its place, and how long it may stay there.
    taken: Option<Instant>,
    patience: Duration,
    documents: mpsc::Receiver<Document>,
    stop: Option<oneshot::Sender<()>>,
    listener: Option<JoinHandle<()>>,
}

impl Printer {
    /// Adds the printer for the person who is signed in here.
    pub fn add(user: String) -> ResultType<Self> {
        START.call_once(|| {});
        clean_up();

        let port = format!("{PORT}{:032x}", rand::random::<u128>());
        let (stop, stopped) = oneshot::channel();
        let (document, documents) = mpsc::channel();
        let (opened, is_open) = mpsc::channel();
        let (at, who) = (port.clone(), user.clone());
        let listener = thread::spawn(move || listen(&at, &who, stopped, opened, document));
        // From here on everything is taken back when something goes wrong.
        let mut printer = Self {
            before: None,
            taken: None,
            patience: Duration::ZERO,
            port,
            user,
            documents,
            stop: Some(stop),
            listener: Some(listener),
        };
        is_open.recv()??;
        printer.keep_default();
        match hold_mode(&printer.user) {
            Ok(()) => printer.patience = PATIENCE,
            Err(e) => log::warn!("Windows chooses the default printer by itself: {e}"),
        }

        port_order("AddPort", &printer.port)?;
        if let Err(e) = add_printer(&printer.port, &printer.user) {
            if e.code() != ERROR_UNKNOWN_PRINTER_DRIVER.to_hresult() {
                bail!("The printer could not be added: {e}");
            }
            switch_on()?;
            add_printer(&printer.port, &printer.user)?;
        }
        Ok(printer)
    }

    /// The next document that was printed here.
    pub fn next(&self) -> Option<Document> {
        self.documents.try_recv().ok()
    }

    pub fn is_for(&self, user: &str) -> bool {
        self.user == user
    }

    /// Puts the default printer back when ours has taken its place.
    pub fn keep_default(&mut self) {
        match default_printer(&self.user) {
            Some(now) if !is_ours(&now) => {
                self.taken = None;
                if self.before.as_ref() != Some(&now) {
                    write_down(&self.user, &now).ok();
                    self.before = Some(now);
                }
            }
            Some(_) => {
                let since = *self.taken.get_or_insert_with(Instant::now);
                if since.elapsed() >= self.patience {
                    if let Some(before) = &self.before {
                        put_back(&self.user, before);
                    }
                }
            }
            None => {}
        }
    }
}

impl Drop for Printer {
    fn drop(&mut self) {
        self.patience = Duration::ZERO;
        self.keep_default();
        remove_printers(&self.port);
        // A document that is still on its way ends here. Windows would wait for it otherwise.
        self.stop.take();
        if let Some(listener) = self.listener.take() {
            listener.join().ok();
        }
        if !remove_port(&self.port, Instant::now() + MOMENT) {
            // It is in nobody's way. The next visit has a port of its own.
            log::info!("Windows keeps the port of the printer until its next start.");
        }
        self.keep_default();
        if default_printer(&self.user).map_or(false, |now| !is_ours(&now)) {
            forget(&self.user);
        }
        free_mode(&self.user);
    }
}

static START: Once = Once::new();

/// Takes away what a stopped program has left here. For the start of the program: it does
/// nothing when a new printer is already on its way.
pub fn at_start() {
    START.call_once(clean_up);
}

fn clean_up() {
    // The default printer comes first. Without ours Windows would choose one by itself.
    let (modes, notes): (Vec<_>, Vec<_>) = notes()
        .into_iter()
        .partition(|(name, _)| name.ends_with(MODE_NOTE));
    for (user, before) in &notes {
        put_back(user, before);
    }
    let was_there = remove_printers(PORT);
    for (user, before) in &notes {
        if put_back(user, before) {
            forget(user);
        }
    }
    for (name, _) in &modes {
        free_mode(name.trim_end_matches(MODE_NOTE));
    }
    // After an error Windows holds a port until its next start. No use to wait for an old one.
    let until = Instant::now() + if was_there { MOMENT } else { Duration::ZERO };
    for port in ports().iter().filter(|port| port.starts_with(PORT)) {
        remove_port(port, until);
    }
}

// ----- The documents

#[tokio::main(flavor = "current_thread")]
async fn listen(
    port: &str,
    user: &str,
    mut stopped: oneshot::Receiver<()>,
    opened: mpsc::Sender<ResultType<()>>,
    documents: mpsc::Sender<Document>,
) {
    let mut pipe = match open(port, user, true) {
        Ok(pipe) => pipe,
        Err(e) => {
            opened.send(Err(e)).ok();
            return;
        }
    };
    opened.send(Ok(())).ok();
    loop {
        tokio::select! {
            _ = &mut stopped => return,
            r = pipe.connect() => if let Err(e) = r {
                log::error!("The printer was not reached: {e}");
            }
        }
        let who = super::at_work();
        // The next document finds an open door while this one is still coming in.
        let mut job = match open(port, user, false) {
            Ok(next) => std::mem::replace(&mut pipe, next),
            Err(e) => {
                log::error!("The printer takes no more documents: {e}");
                return;
            }
        };
        tokio::select! {
            _ = &mut stopped => return,
            r = take(&mut job) => match r {
                Ok(data) if data.is_empty() => {}
                Ok(data) => {
                    documents.send((who, data)).ok();
                }
                Err(e) => log::error!("A document did not come in: {e}"),
            }
        }
    }
}

async fn take(job: &mut NamedPipeServer) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    let mut part = vec![0; 256 * 1024];
    loop {
        match timeout(SILENT, job.read(&mut part)).await? {
            Ok(0) => return Ok(data),
            // The rest of a document that is too large is read and dropped. Windows would send
            // it again and again otherwise.
            Ok(n) => {
                let room = MOST - data.len();
                data.extend_from_slice(&part[..n.min(room)]);
            }
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => return Ok(data),
            Err(e) => return Err(e),
        }
    }
}

/// Opens the pipe. Only Windows itself and the person who is signed in here can write to it,
/// and only from this computer. The newer versions of Windows open it in the name of this
/// person and want every right (GA), also when they only write.
fn open(port: &str, user: &str, first: bool) -> ResultType<NamedPipeServer> {
    let mut text = format!("D:P(A;;GA;;;SY)(A;;GRGW;;;BA)(A;;GA;;;{user})");
    for programs in SHUT_IN {
        text += &format!("(A;;GA;;;{programs})");
    }
    let rights = Rights::new(&(text + "S:(ML;;NW;;;LW)"))?;
    let mut rights = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: rights.0 .0,
        bInheritHandle: false.into(),
    };
    let pipe = unsafe {
        ServerOptions::new()
            .first_pipe_instance(first)
            .reject_remote_clients(true)
            .create_with_security_attributes_raw(port, &mut rights as *mut _ as *mut c_void)?
    };
    Ok(pipe)
}

/// A list of rights in the short form of Windows, made for one call.
struct Rights(PSECURITY_DESCRIPTOR);

impl Rights {
    fn new(text: &str) -> windows::core::Result<Self> {
        let mut list = PSECURITY_DESCRIPTOR::default();
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &HSTRING::from(text),
                1,
                &mut list,
                None,
            )?;
        }
        Ok(Self(list))
    }
}

impl Drop for Rights {
    fn drop(&mut self) {
        unsafe {
            LocalFree(Some(HLOCAL(self.0 .0)));
        }
    }
}

// ----- Printer and port

/// Everybody else is refused at once. Without this, their document would wait in the list of
/// Windows for a pipe that never opens for them.
fn add_printer(port: &str, user: &str) -> windows::core::Result<()> {
    let mut rights = "O:SYG:SYD:P(A;OIIO;GA;;;CO)(A;;LCSDRCWDWO;;;BA)(A;OIIO;GA;;;BA)".to_owned();
    for service in ["SY", PRINT_SERVICE] {
        rights += &format!("(A;;LCSWSDRCWDWO;;;{service})(A;OIIO;GA;;;{service})");
    }
    for who in [user].into_iter().chain(SHUT_IN) {
        rights += &format!("(A;;SWRC;;;{who})(A;CIIO;GX;;;{who})");
    }
    let rights = Rights::new(&rights)?;

    let text = |t: &str| HSTRING::from(t);
    let (name, port, driver) = (text(NAME), text(port), text(DRIVER));
    let (by, kind) = (text("winprint"), text("RAW"));
    let comment = text("Prints next to the person who is connected. Gone after the visit.");
    let place = |t: &HSTRING| PWSTR(t.as_ptr() as *mut _);
    let printer = PRINTER_INFO_2W {
        pPrinterName: place(&name),
        pPortName: place(&port),
        pDriverName: place(&driver),
        pComment: place(&comment),
        pPrintProcessor: place(&by),
        pDatatype: place(&kind),
        Attributes: PRINTER_ATTRIBUTE_LOCAL,
        pSecurityDescriptor: rights.0,
        ..Default::default()
    };
    unsafe {
        let printer = AddPrinterW(PCWSTR::null(), 2, &printer as *const _ as *const u8)?;
        ClosePrinter(PRINTER_HANDLE { Value: printer.0 })
    }
}

/// Removes our printers whose port begins like this, with the documents that wait there. Says
/// whether there was one.
fn remove_printers(port: &str) -> bool {
    let start = Instant::now();
    let mut was_there = false;
    loop {
        let ours: Vec<String> = printers()
            .into_iter()
            .filter(|(_, at)| at.starts_with(port))
            .map(|(name, _)| name)
            .collect();
        if ours.is_empty() {
            return was_there;
        }
        was_there = true;
        for name in &ours {
            if let Err(e) = remove_printer(name) {
                log::debug!("The printer is not gone yet: {e}");
            }
        }
        if start.elapsed() > MOMENT {
            return was_there;
        }
        thread::sleep(Duration::from_millis(200));
    }
}

fn remove_printer(name: &str) -> windows::core::Result<()> {
    let printer = open_printer(name, PRINTER_ALL_ACCESS)?;
    unsafe {
        SetPrinterW(printer, 0, None, PRINTER_CONTROL_PURGE).ok();
        let r = DeletePrinter(printer);
        ClosePrinter(printer).ok();
        r
    }
}

/// Says whether the port is gone.
fn remove_port(port: &str, until: Instant) -> bool {
    while let Err(e) = port_order("DeletePort", port) {
        if Instant::now() >= until {
            log::debug!("The port of the printer is still there: {e}");
            return false;
        }
        thread::sleep(Duration::from_millis(200));
    }
    true
}

fn open_printer(name: &str, rights: PRINTER_ACCESS_RIGHTS) -> windows::core::Result<PRINTER_HANDLE> {
    let mut printer = PRINTER_HANDLE::default();
    let with = PRINTER_DEFAULTSW {
        pDatatype: PWSTR::null(),
        pDevMode: null_mut(),
        DesiredAccess: rights,
    };
    unsafe { OpenPrinterW(&HSTRING::from(name), &mut printer, Some(&with))? };
    Ok(printer)
}

/// AddPort or DeletePort at Windows' own "Local Port".
fn port_order(order: &str, port: &str) -> ResultType<()> {
    let desk = open_printer(",XcvMonitor Local Port", SERVER_ACCESS_ADMINISTER)?;
    let name: Vec<u8> = port
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    let (mut needed, mut state) = (0, 0);
    let (done, error) = unsafe {
        let done = XcvDataW(
            HANDLE(desk.Value),
            &HSTRING::from(order),
            Some(&name),
            None,
            &mut needed,
            Some(&mut state),
        );
        let error = io::Error::last_os_error();
        ClosePrinter(desk).ok();
        (done.as_bool(), error)
    };
    if !done {
        bail!("{order}: {error}");
    }
    if state != 0 {
        bail!("{order}: {}", io::Error::from_raw_os_error(state as i32));
    }
    Ok(())
}

/// Name and port of every printer of this computer.
fn printers() -> Vec<(String, String)> {
    let mut size = 0;
    let mut count = 0;
    let mut room: Vec<u64> = Vec::new();
    unsafe {
        // A printer can come in between the two questions.
        for _ in 0..5 {
            let r = EnumPrintersW(
                PRINTER_ENUM_LOCAL,
                PCWSTR::null(),
                2,
                Some(as_bytes(&mut room)),
                &mut size,
                &mut count,
            );
            if r.is_ok() {
                let list = room.as_ptr() as *const PRINTER_INFO_2W;
                return (0..count as usize)
                    .map(|i| &*list.add(i))
                    .map(|p| (read(p.pPrinterName), read(p.pPortName)))
                    .collect();
            }
            room = vec![0; size as usize / 8 + 1];
        }
    }
    Vec::new()
}

fn ports() -> Vec<String> {
    let mut size = 0;
    let mut count = 0;
    let mut room: Vec<u64> = Vec::new();
    unsafe {
        for _ in 0..5 {
            let r = EnumPortsW(
                PCWSTR::null(),
                1,
                Some(as_bytes(&mut room)),
                &mut size,
                &mut count,
            );
            if r.as_bool() {
                let list = room.as_ptr() as *const PORT_INFO_1W;
                return (0..count as usize)
                    .map(|i| read((*list.add(i)).pName))
                    .collect();
            }
            room = vec![0; size as usize / 8 + 1];
        }
    }
    Vec::new()
}

unsafe fn as_bytes(room: &mut [u64]) -> &mut [u8] {
    std::slice::from_raw_parts_mut(room.as_mut_ptr() as *mut u8, room.len() * 8)
}

unsafe fn read(text: PWSTR) -> String {
    if text.is_null() {
        String::new()
    } else {
        String::from_utf16_lossy(text.as_wide())
    }
}

/// Switches the part of Windows on that brings the driver. Tried once.
fn switch_on() -> ResultType<()> {
    static TRIED: AtomicBool = AtomicBool::new(false);
    if TRIED.swap(true, Ordering::SeqCst) {
        bail!("Windows has no driver \"{DRIVER}\" here.");
    }
    log::info!("The part {PART} of Windows is off, it is switched on now.");
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_owned());
    let r = Command::new(format!(r"{windows}\System32\dism.exe"))
        .args(["/Online", "/Enable-Feature", "/NoRestart", "/Quiet"])
        .arg(format!("/FeatureName:{PART}"))
        .creation_flags(CREATE_NO_WINDOW)
        .status()?;
    log::info!("Done: {r}");
    Ok(())
}

// ----- The person who is signed in here

/// Their number in Windows (SID). An error means that nobody is signed in to this session.
pub fn user_of(session: u32) -> ResultType<String> {
    unsafe {
        let mut token = HANDLE::default();
        WTSQueryUserToken(session, &mut token)?;
        let user = sid_of(token);
        CloseHandle(token).ok();
        user
    }
}

unsafe fn sid_of(token: HANDLE) -> ResultType<String> {
    let mut size = 0;
    GetTokenInformation(token, TokenUser, None, 0, &mut size).ok();
    let mut room = vec![0u64; size as usize / 8 + 1];
    let at = room.as_mut_ptr() as *mut c_void;
    GetTokenInformation(token, TokenUser, Some(at), size, &mut size)?;
    let user = &*(at as *const TOKEN_USER);
    let mut text = PWSTR::null();
    ConvertSidToStringSidW(user.User.Sid, &mut text)?;
    let sid = read(text);
    LocalFree(Some(HLOCAL(text.0 as *mut c_void)));
    Ok(sid)
}

fn choice_of(user: &str, rights: u32) -> io::Result<RegKey> {
    RegKey::predef(HKEY_USERS).open_subkey_with_flags(
        format!(r"{user}\Software\Microsoft\Windows NT\CurrentVersion\Windows"),
        rights,
    )
}

/// As long as no program has ever asked for the default printer of a person, there is none, and
/// Windows would take ours as soon as it is added. So it is asked here, in the name of this person:
/// then it chooses one of the others and writes it down.
pub fn settle_default(session: u32) {
    // In a thread of its own. So nothing else can ever run in the name of this person.
    let asked = thread::spawn(move || unsafe {
        let mut token = HANDLE::default();
        WTSQueryUserToken(session, &mut token)?;
        let asked = ImpersonateLoggedOnUser(token).map(|_| {
            let mut name = vec![0u16; 1024];
            let mut size = name.len() as u32;
            // No printer at all is no mistake.
            let _ = GetDefaultPrinterW(Some(PWSTR(name.as_mut_ptr())), &mut size);
            RevertToSelf().ok();
        });
        CloseHandle(token).ok();
        asked
    });
    if let Ok(Err(e)) = asked.join() {
        log::warn!("Windows could not be asked for the default printer: {e}");
    }
}

/// As Windows writes it down: name, "winspool" and port, with commas in between.
fn default_printer(user: &str) -> Option<String> {
    let device: String = choice_of(user, KEY_READ).ok()?.get_value("Device").ok()?;
    Some(device).filter(|d| !d.is_empty())
}

fn is_ours(device: &str) -> bool {
    device.split(',').next() == Some(NAME)
}

/// Puts the default printer back when ours has taken its place. Says whether another one than
/// ours is the default printer now.
fn put_back(user: &str, before: &str) -> bool {
    let done = || -> io::Result<bool> {
        // Looked at and written through the same open key. Nobody can put another one in between.
        let choice = choice_of(user, KEY_READ | KEY_WRITE)?;
        let now: String = choice.get_value("Device")?;
        if !is_ours(&now) {
            return Ok(false);
        }
        choice.set_value("Device", &before)?;
        Ok(true)
    };
    match done() {
        Ok(true) => {
            log::info!("The default printer is as before.");
            // Programs that are open look again.
            unsafe {
                let what = LPARAM(w!("windows").0 as isize);
                SendMessageTimeoutW(
                    HWND_BROADCAST,
                    WM_SETTINGCHANGE,
                    WPARAM(0),
                    what,
                    SMTO_ABORTIFHUNG,
                    200,
                    None,
                );
            }
            true
        }
        Ok(false) => true,
        Err(e) => {
            log::warn!("The default printer could not be looked at: {e}");
            false
        }
    }
}

/// As long as our printer is there, Windows does not choose the default printer by itself. It
/// would take ours after every document.
fn hold_mode(user: &str) -> io::Result<()> {
    let choice = choice_of(user, KEY_READ | KEY_WRITE)?;
    let before: Option<u32> = choice.get_value(MODE).ok();
    if before != Some(1) {
        let before = before.map(|mode| mode.to_string()).unwrap_or_default();
        write_down(&format!("{user}{MODE_NOTE}"), &before)?;
        choice.set_value(MODE, &1u32)?;
    }
    Ok(())
}

/// Windows chooses again when it did so before. Of a person who has signed out the note stays
/// until the next time.
fn free_mode(user: &str) {
    let note = format!("{user}{MODE_NOTE}");
    let done = || -> io::Result<()> {
        let notes = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(NOTES)?;
        let before: String = notes.get_value(&note)?;
        let choice = choice_of(user, KEY_READ | KEY_WRITE)?;
        match before.parse::<u32>() {
            Ok(mode) => choice.set_value(MODE, &mode),
            Err(_) => {
                choice.delete_value(MODE).ok();
                Ok(())
            }
        }
    };
    if done().is_ok() {
        forget(&note);
    }
}

/// Person and default printer, as written down, and what is noted with MODE_NOTE.
fn notes() -> Vec<(String, String)> {
    let Ok(notes) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(NOTES) else {
        return Vec::new();
    };
    notes
        .enum_values()
        .flatten()
        .filter_map(|(user, _)| notes.get_value(&user).ok().map(|before| (user, before)))
        .collect()
}

fn write_down(user: &str, before: &str) -> io::Result<()> {
    let (notes, _) = RegKey::predef(HKEY_LOCAL_MACHINE).create_subkey(NOTES)?;
    notes.set_value(user, &before)
}

fn forget(user: &str) {
    let all = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(notes) = all.open_subkey_with_flags(NOTES, KEY_READ | KEY_WRITE) {
        notes.delete_value(user).ok();
        if notes.enum_values().next().is_none() {
            all.delete_subkey(NOTES).ok();
        }
    }
}
