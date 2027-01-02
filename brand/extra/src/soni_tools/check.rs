//! The part of hints.rs that only Windows can answer: which programs have a connection, what can
//! be unplugged, and whether a program has a valid signature. It changes nothing.

use super::{
    hints::{self, Hint, Line},
    look,
};
use hbb_common::log;
use std::{
    collections::HashMap,
    ffi::c_void,
    fs::{self, File},
    mem::{size_of, size_of_val},
    os::windows::{fs::MetadataExt, io::AsRawHandle},
    sync::mpsc::{channel, Receiver, Sender},
};
use windows::{
    core::{w, HRESULT, HSTRING, PCWSTR},
    Win32::{
        Foundation::{
            CloseHandle, CERT_E_CHAINING, CERT_E_EXPIRED, CERT_E_REVOKED, CERT_E_UNTRUSTEDROOT,
            ERROR_INSUFFICIENT_BUFFER, HANDLE, HWND, S_OK, TRUST_E_BAD_DIGEST,
            TRUST_E_EXPLICIT_DISTRUST, TRUST_E_NOSIGNATURE,
        },
        NetworkManagement::IpHelper::{GetExtendedTcpTable, TCP_TABLE_OWNER_PID_ALL},
        Security::{
            Cryptography::Catalog::{
                CryptCATAdminAcquireContext2, CryptCATAdminCalcHashFromFileHandle2,
                CryptCATAdminEnumCatalogFromHash, CryptCATAdminReleaseCatalogContext,
                CryptCATAdminReleaseContext,
            },
            WinTrust::{
                WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0,
                WINTRUST_DATA_PROVIDER_FLAGS, WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL,
                WTD_CHOICE_FILE, WTD_REVOCATION_CHECK_NONE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE,
                WTD_STATEACTION_VERIFY, WTD_UI_NONE,
            },
        },
        Storage::FileSystem::{
            BusTypeUsb, CreateFileW, GetDriveTypeW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ,
            FILE_SHARE_WRITE, OPEN_EXISTING,
        },
        System::{
            Ioctl::{
                IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_DEVICE_DESCRIPTOR, STORAGE_PROPERTY_QUERY,
            },
            IO::DeviceIoControl,
        },
    },
};

/// To check the signature of a larger file would keep the disk busy. There it is enough to have one.
const LARGE: u64 = 500 * 1024 * 1024;
const MOST_KNOWN: usize = 1000;

/// Every connection of this computer, and every port on which a program waits.
pub fn connections() -> Vec<Line> {
    const SHORT: u32 = 2;
    const LONG: u32 = 23;
    let mut all = hints::lines_in(&table(SHORT), false);
    all.extend(hints::lines_in(&table(LONG), true));
    all
}

/// Windows' list for one kind of addresses.
fn table(kind: u32) -> Vec<u32> {
    const MOST: u32 = 16 * 1024 * 1024;
    let mut size: u32 = 64 * 1024;
    // The list can grow between two questions.
    for _ in 0..5 {
        let mut table = vec![0u32; size as usize / 4];
        let into = Some(table.as_mut_ptr() as *mut c_void);
        let what = TCP_TABLE_OWNER_PID_ALL;
        let result = unsafe { GetExtendedTcpTable(into, &mut size, false, kind, what, 0) };
        if result == 0 {
            return table;
        }
        if result != ERROR_INSUFFICIENT_BUFFER.0 || size > MOST {
            break;
        }
        size += 4096;
    }
    Vec::new()
}

/// True for a path on one of this computer's own drives. Everybody can name another computer in the
/// lists of Windows, and whoever asks for a file there shows that computer who is asking.
pub fn is_here(path: &str) -> bool {
    // What can be unplugged, hard disks, CDs, and drives in the memory.
    matches!(kind_of_drive(path), Some(2 | 3 | 5 | 6))
}

/// True for a path on a drive that is not there right now.
pub fn is_unplugged(path: &str) -> bool {
    matches!(kind_of_drive(path), Some(0 | 1))
}

fn kind_of_drive(path: &str) -> Option<u32> {
    let [drive, b':', b'\\' | b'/', ..] = path.as_bytes() else {
        return None;
    };
    let drive = drive.is_ascii_alphabetic().then(|| format!(r"{}:\", *drive as char))?;
    Some(unsafe { GetDriveTypeW(&HSTRING::from(drive)) })
}

/// True for a USB stick, a hard disk with a USB cable, and a CD. `drive` is such as `e:\`.
pub fn is_plugged_in(drive: &str) -> bool {
    const REMOVABLE: u32 = 2;
    const FIXED: u32 = 3;
    const CD: u32 = 5;
    match unsafe { GetDriveTypeW(&HSTRING::from(drive)) } {
        REMOVABLE | CD => true,
        FIXED => is_usb(drive).unwrap_or_default(),
        _ => false,
    }
}

fn is_usb(drive: &str) -> Option<bool> {
    let name = HSTRING::from(format!(r"\\.\{}", drive.get(..2)?));
    // All zero: a standard question about the device itself.
    let ask = STORAGE_PROPERTY_QUERY::default();
    // The names of the device come along after the part that counts here.
    let mut answer = [0u64; 128];
    let (size, mut length) = (size_of_val(&answer) as u32, 0);
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
    let told = unsafe {
        // Without the right to read or write, so a disk that sleeps is not woken up.
        let plain = FILE_FLAGS_AND_ATTRIBUTES(0);
        let device = CreateFileW(&name, 0, share, None, OPEN_EXISTING, plain, None).ok()?;
        let told = DeviceIoControl(
            device,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(&ask as *const _ as *const c_void),
            size_of_val(&ask) as u32,
            Some(answer.as_mut_ptr() as *mut c_void),
            size,
            Some(&mut length),
            None,
        );
        CloseHandle(device).ok();
        told
    };
    if told.is_err() || (length as usize) < size_of::<STORAGE_DEVICE_DESCRIPTOR>() {
        return None;
    }
    let device = unsafe { &*(answer.as_ptr() as *const STORAGE_DEVICE_DESCRIPTOR) };
    Some(device.BusType == BusTypeUsb)
}

/// Looks at the signatures of programs, one after the other, in a thread that steps back for
/// everything else.
pub struct Checker {
    ask: Sender<String>,
    told: Receiver<Hint>,
}

impl Checker {
    pub fn new() -> Option<Self> {
        let (ask, asked) = channel::<String>();
        let (tell, told) = channel();
        let work = move || {
            look::step_back();
            // Files that were looked at, with their size and time.
            let mut known: HashMap<String, ((u64, u64), bool)> = HashMap::new();
            for path in asked {
                let Ok(there) = fs::metadata(&path) else {
                    continue;
                };
                let state = (there.file_size(), there.last_write_time());
                let is_signed = match known.get(&path) {
                    Some((before, is_signed)) if *before == state => *is_signed,
                    _ => {
                        // When Windows cannot tell, nobody is worried.
                        let is_signed = is_signed(&path, there.file_size()).unwrap_or(true);
                        if known.len() >= MOST_KNOWN {
                            known.clear();
                        }
                        known.insert(path.clone(), (state, is_signed));
                        is_signed
                    }
                };
                let name = (!is_signed).then(|| look::title_of(&path)).flatten();
                let hint = name.map(|name| Hint {
                    what: "unsigned",
                    name,
                    place: path,
                    port: 0,
                });
                if hint.map_or(false, |hint| tell.send(hint).is_err()) {
                    break;
                }
            }
        };
        let thread = std::thread::Builder::new().name("soni_tools_check".to_owned());
        match thread.spawn(work) {
            Ok(_) => Some(Self { ask, told }),
            Err(err) => {
                log::error!("Nobody looks at signatures: {err}");
                None
            }
        }
    }

    /// Lets a program have its turn. What comes out of it is in `told` some time later.
    pub fn ask(&self, path: String) {
        self.ask.send(path).ok();
    }

    pub fn told(&self) -> Vec<Hint> {
        self.told.try_iter().collect()
    }
}

/// False when nobody has signed the file, when it was changed afterwards, or when nobody knows who
/// has signed it. None when Windows cannot tell.
fn is_signed(path: &str, size: u64) -> Option<bool> {
    if size > LARGE {
        return Some(!look::signer(path).is_empty());
    }
    let result = match verify(path, WTD_CACHE_ONLY_URL_RETRIEVAL) {
        // Windows fetches some of the certificates only when somebody needs them.
        CERT_E_UNTRUSTEDROOT | CERT_E_CHAINING => verify(path, WINTRUST_DATA_PROVIDER_FLAGS(0)),
        result => result,
    };
    match result {
        S_OK | CERT_E_EXPIRED => Some(true),
        TRUST_E_NOSIGNATURE => is_in_catalog(path),
        TRUST_E_BAD_DIGEST
        | TRUST_E_EXPLICIT_DISTRUST
        | CERT_E_UNTRUSTEDROOT
        | CERT_E_CHAINING
        | CERT_E_REVOKED => Some(false),
        strange => {
            log::info!("No word about the signature of {path}: {strange:?}");
            None
        }
    }
}

/// Lets Windows check the signature in a file, without any window.
fn verify(path: &str, more: WINTRUST_DATA_PROVIDER_FLAGS) -> HRESULT {
    let path = HSTRING::from(path);
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(path.as_ptr()),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WINTRUST_DATA_PROVIDER_FLAGS(WTD_REVOCATION_CHECK_NONE.0 | more.0),
        ..Default::default()
    };
    // No window belongs to this, and nobody is asked.
    let nobody = HWND(-1isize as *mut c_void);
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    unsafe {
        let result = WinVerifyTrust(nobody, &mut action, &mut data as *mut _ as *mut c_void);
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(nobody, &mut action, &mut data as *mut _ as *mut c_void);
        HRESULT(result)
    }
}

/// Many parts of Windows have no signature of their own. They stand in lists that are signed.
fn is_in_catalog(path: &str) -> Option<bool> {
    let file = File::open(path).ok()?;
    let mut sum = [0u8; 64];
    let mut length = sum.len() as u32;
    let mut lists = 0;
    unsafe {
        CryptCATAdminAcquireContext2(&mut lists, None, w!("SHA256"), None, None).ok()?;
        let file = HANDLE(file.as_raw_handle());
        let into = Some(sum.as_mut_ptr());
        let summed = CryptCATAdminCalcHashFromFileHandle2(lists, file, &mut length, into, None);
        // Windows makes no sum of a program that has something behind its signature. Then it cannot
        // stand in any list.
        let sum = summed.ok().and_then(|_| sum.get(..length as usize));
        let list = sum.map_or(0, |sum| CryptCATAdminEnumCatalogFromHash(lists, sum, None, None));
        if list != 0 {
            let _ = CryptCATAdminReleaseCatalogContext(lists, list, 0);
        }
        let _ = CryptCATAdminReleaseContext(lists, 0);
        Some(list != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    /// Needs a real Windows.
    #[test]
    fn soni_tools_signatures() {
        let folder = std::env::temp_dir().join(format!("soni-tools-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let windows = PathBuf::from(std::env::var("SystemRoot").unwrap());
        let changed = |from: &Path, name: &str, change: &dyn Fn(&mut Vec<u8>)| {
            let mut bytes = fs::read(from).unwrap();
            change(&mut bytes);
            let to = folder.join(name);
            fs::write(&to, bytes).unwrap();
            to
        };
        let own = std::env::current_exe().unwrap();
        // One has its signature inside, the other one stands in a list of Windows.
        let inside = windows.join("explorer.exe");
        let listed = windows.join(r"System32\PING.EXE");
        let mut all = vec![(inside.clone(), true), (listed.clone(), true), (own, false)];
        for (from, name) in [(&inside, "inside"), (&listed, "listed")] {
            let middle = |bytes: &mut Vec<u8>| {
                let at = bytes.len() / 2;
                bytes[at] ^= 1;
            };
            let longer = |bytes: &mut Vec<u8>| bytes.extend_from_slice(&[7; 64]);
            all.push((changed(from, &format!("{name}-copy.exe"), &|_| ()), true));
            all.push((changed(from, &format!("{name}-changed.exe"), &middle), false));
            all.push((changed(from, &format!("{name}-longer.exe"), &longer), false));
        }
        let mut wrong = 0;
        for (path, is_good) in &all {
            let path = path.to_str().unwrap();
            let told = is_signed(path, 1);
            let code = verify(path, WTD_CACHE_ONLY_URL_RETRIEVAL);
            println!("{told:?} {code:?} {path}");
            wrong += usize::from(told != Some(*is_good));
        }
        fs::remove_dir_all(&folder).ok();
        assert_eq!(wrong, 0);
    }
}
