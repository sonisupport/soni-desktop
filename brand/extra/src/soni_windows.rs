//! A visitor mostly looks at one screen of a computer that has several. This part keeps the
//! programs there where the visitor looks:
//!
//! * One press brings all open windows to the screen on view, another one puts them back.
//! * A window that opens during the visit, or comes to the front, on a screen that nobody has on
//!   view moves over to the one that is. Not while somebody at the computer is working there, and
//!   not for a visitor who only watches and never used the mouse.
//!
//! Only windows with a title bar or a place in the taskbar are touched: no menus, no tips, nothing
//! of Windows itself. A window that fills a whole screen without a frame stays where it is, such
//! as a film, a slide show or the prices on a screen for customers.

use std::time::Duration;

/// Somebody at the computer counts as working for so long after their last move or key.
#[cfg_attr(not(windows), allow(dead_code))]
const AT_WORK: Duration = Duration::from_secs(60);

/// What the visitor does reaches Windows a little later than this program.
#[cfg_attr(not(windows), allow(dead_code))]
const ON_ITS_WAY: Duration = Duration::from_millis(700);

/// A part of the desktop, in real dots.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Area {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            left: x,
            top: y,
            right: x.saturating_add(width),
            bottom: y.saturating_add(height),
        }
    }

    fn width(&self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    fn height(&self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }

    fn holds(&self, (x, y): (i32, i32)) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    /// So much of this area lies in the other one.
    fn inside(&self, other: &Self) -> i64 {
        let width = self.right.min(other.right) as i64 - self.left.max(other.left) as i64;
        let height = self.bottom.min(other.bottom) as i64 - self.top.max(other.top) as i64;
        width.max(0) * height.max(0)
    }

    /// At least half of it is to be seen on this screen.
    fn is_on(&self, screen: &Self) -> bool {
        self.inside(screen) * 2 >= self.width() as i64 * self.height() as i64
    }
}

/// Where a window stands within its screen, each from 0 (left, top) to 1 (right, bottom). What
/// was in the middle or at the right edge is there on a screen of another size too.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Share(f64, f64);

#[cfg_attr(not(windows), allow(dead_code))]
impl Share {
    fn of(window: &Area, screen: &Area) -> Self {
        let share = |start: i32, size: i32, from: i32, room: i32| {
            let free = room - size;
            if free <= 0 {
                0.0
            } else {
                (start - from).clamp(0, free) as f64 / free as f64
            }
        };
        Self(
            share(window.left, window.width(), screen.left, screen.width()),
            share(window.top, window.height(), screen.top, screen.height()),
        )
    }

    /// The same place on another screen, for a window of this size. It never begins outside, so
    /// the title bar can always be reached.
    fn on(&self, screen: &Area, width: i32, height: i32) -> (i32, i32) {
        let place = |share: f64, from: i32, free: i32| from + (share * free.max(0) as f64).round() as i32;
        (
            place(self.0, screen.left, screen.width() - width),
            place(self.1, screen.top, screen.height() - height),
        )
    }
}

/// How a window presents itself.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Debug, Default)]
struct Look {
    class: String,
    style: u32,
    extra: u32,
    owned: bool,
    titled: bool,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Look {
    const FRAME: u32 = 0x00C0_0000;
    const CHILD: u32 = 0x4000_0000;
    const CLICKS_GO_THROUGH: u32 = 0x20;
    const SMALL_TOOL: u32 = 0x80;
    const IN_TASKBAR: u32 = 0x4_0000;
    const NEVER_ACTIVE: u32 = 0x800_0000;

    /// Parts of Windows itself: the desktop, taskbars, the start menu, the list of Alt+Tab, menus
    /// and tips.
    const WINDOWS_ITSELF: [&'static str; 18] = [
        "Progman",
        "WorkerW",
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
        "NotifyIconOverflowWindow",
        "TopLevelWindowForOverflowXamlIsland",
        "XamlExplorerHostIslandWindow",
        "Windows.UI.Core.CoreWindow",
        "MultitaskingViewFrame",
        "ForegroundStaging",
        "TaskListThumbnailWnd",
        "Shell_InputSwitchTopLevelWindow",
        "IPTip_Main_Window",
        "WindowsScreenSaverClass",
        "tooltips_class32",
        "SysShadow",
        "#32768",
        "IME",
    ];

    /// What a person calls a window.
    fn is_window(&self) -> bool {
        let has_frame = self.style & Self::FRAME == Self::FRAME;
        // A question with a look of its own. Lists and tips that fold out are never active.
        let is_question = self.owned && self.extra & (Self::SMALL_TOOL | Self::NEVER_ACTIVE) == 0;
        self.style & Self::CHILD == 0
            && self.extra & Self::CLICKS_GO_THROUGH == 0
            && (has_frame || is_question || self.in_taskbar() || self.class == "#32770")
            && !Self::WINDOWS_ITSELF.contains(&self.class.as_str())
    }

    fn in_taskbar(&self) -> bool {
        self.extra & Self::IN_TASKBAR != 0
            || (!self.owned && self.titled && self.extra & Self::SMALL_TOOL == 0)
    }

    /// Without a frame and as big as the whole screen: a film, a slide show, a screen for customers.
    fn fills(&self, window: &Area, screen: &Area) -> bool {
        self.style & Self::FRAME != Self::FRAME
            && window.left <= screen.left
            && window.top <= screen.top
            && window.right >= screen.right
            && window.bottom >= screen.bottom
    }
}

/// Mouse and keyboard are in the hands of somebody at the computer itself, so the windows that
/// open now are theirs. Both times count back from now: the last input of all, and the visitor's
/// last one. The pointer has moved so many dots from where the visitor left it. A few are a mouse
/// that trembles on its table, which is nobody at work. None at all is a key or a click.
#[cfg_attr(not(windows), allow(dead_code))]
fn is_somebody_there(any: Duration, visitor: Duration, moved: i32) -> bool {
    let trembles = (1..=12).contains(&moved);
    !trembles && any < AT_WORK && any.saturating_add(ON_ITS_WAY) < visitor
}

/// Where a window has to go: nowhere while it is to be seen, else to the screen where the visitor
/// used the mouse last.
#[cfg_attr(not(windows), allow(dead_code))]
fn wanted(window: &Area, on_view: &[Area], pointer: (i32, i32)) -> Option<Area> {
    if on_view.iter().any(|screen| window.is_on(screen)) {
        return None;
    }
    let used = on_view.iter().find(|screen| screen.holds(pointer));
    used.or_else(|| on_view.first()).copied()
}

/// What the visitor asked for.
#[derive(Debug, PartialEq)]
pub enum Wish {
    /// All windows to the screen with this number.
    Bring(usize),
    /// The visitor has all screens in one picture, so to the one with the window in front.
    Here,
    Back,
}

pub fn wish(text: &str) -> Option<Wish> {
    match text.trim() {
        "back" => Some(Wish::Back),
        "here" => Some(Wish::Here),
        number => number.parse().ok().map(Wish::Bring),
    }
}

#[cfg(windows)]
pub use work::{allow, follow, on_view};

#[cfg(windows)]
mod work {
    use super::*;
    use hbb_common::log;
    use std::{
        cell::RefCell,
        sync::{
            atomic::{AtomicBool, Ordering},
            Mutex,
        },
        thread::sleep,
        time::Instant,
    };
    use winapi::{
        shared::{
            minwindef::{BOOL, DWORD, LPARAM, TRUE},
            windef::{HMONITOR, HWINEVENTHOOK, HWND, RECT},
        },
        um::{sysinfoapi::GetTickCount, winuser::*},
    };

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmGetWindowAttribute(
            window: HWND,
            what: u32,
            value: *mut winapi::ctypes::c_void,
            size: u32,
        ) -> i32;
    }

    const DWMWA_CLOAKED: u32 = 14;

    impl From<RECT> for Area {
        fn from(rect: RECT) -> Self {
            Self {
                left: rect.left,
                top: rect.top,
                right: rect.right,
                bottom: rect.bottom,
            }
        }
    }

    impl From<Area> for RECT {
        fn from(area: Area) -> Self {
            Self {
                left: area.left,
                top: area.top,
                right: area.right,
                bottom: area.bottom,
            }
        }
    }

    /// A screen: all of it, and what the taskbar leaves free.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Screen {
        all: Area,
        free: Area,
    }

    impl Screen {
        fn read(monitor: HMONITOR) -> Option<Self> {
            let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
            info.cbSize = std::mem::size_of::<MONITORINFO>() as _;
            if monitor.is_null() || unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
                return None;
            }
            Some(Self {
                all: info.rcMonitor.into(),
                free: info.rcWork.into(),
            })
        }

        fn at(area: &Area) -> Option<Self> {
            Self::read(unsafe { MonitorFromRect(&(*area).into(), MONITOR_DEFAULTTONEAREST) })
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum State {
        Open,
        Full,
        Small,
    }

    /// A window as it was before it moved.
    #[derive(Clone, Copy)]
    struct Before {
        window: isize,
        process: u32,
        state: State,
        area: Area,
        placement: WINDOWPLACEMENT,
        /// The screen it was brought to.
        to: Area,
    }

    /// The screens on view, for each visit that may use mouse and keyboard.
    static VISITS: Mutex<Vec<(i32, Vec<Area>)>> = Mutex::new(Vec::new());
    /// The switch in the console. An older console does not have it.
    static ALLOWED: AtomicBool = AtomicBool::new(true);
    static WATCHING: AtomicBool = AtomicBool::new(false);
    /// Where the windows were that a press brought over, those in front first.
    static MOVED: Mutex<Vec<Before>> = Mutex::new(Vec::new());

    thread_local! {
        /// What Windows told the watching thread: the kind of news and the window.
        static NEWS: RefCell<Vec<(DWORD, isize)>> = RefCell::new(Vec::new());
    }

    pub fn allow(yes: bool) {
        ALLOWED.store(yes, Ordering::Relaxed);
    }

    /// Notes which screens this visit has on view. None: it is over, or only watches.
    pub fn on_view(visit: i32, screens: Vec<Area>) {
        let mut visits = VISITS.lock().unwrap();
        visits.retain(|(id, _)| *id != visit);
        if screens.is_empty() {
            return;
        }
        visits.push((visit, screens));
        // Decided under the same lock as the end of the watch, so none gets lost.
        if !WATCHING.swap(true, Ordering::SeqCst) {
            std::thread::spawn(watch);
        }
    }

    fn look(window: HWND) -> Look {
        let mut name = [0u16; 128];
        unsafe {
            let length = GetClassNameW(window, name.as_mut_ptr(), name.len() as _).max(0) as usize;
            Look {
                class: String::from_utf16_lossy(&name[..length.min(name.len())]),
                style: GetWindowLongW(window, GWL_STYLE) as u32,
                extra: GetWindowLongW(window, GWL_EXSTYLE) as u32,
                owned: !GetWindow(window, GW_OWNER).is_null(),
                titled: GetWindowTextLengthW(window) > 0,
            }
        }
    }

    fn area(window: HWND) -> Option<Area> {
        let mut rect: RECT = unsafe { std::mem::zeroed() };
        (unsafe { GetWindowRect(window, &mut rect) } != 0).then(|| rect.into())
    }

    fn placement(window: HWND) -> Option<WINDOWPLACEMENT> {
        let mut placement: WINDOWPLACEMENT = unsafe { std::mem::zeroed() };
        placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as _;
        (unsafe { GetWindowPlacement(window, &mut placement) } != 0).then_some(placement)
    }

    fn process(window: HWND) -> u32 {
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(window, &mut process) };
        process
    }

    fn state(window: HWND) -> State {
        unsafe {
            if IsIconic(window) != 0 {
                State::Small
            } else if IsZoomed(window) != 0 {
                State::Full
            } else {
                State::Open
            }
        }
    }

    /// Windows calls a window "cloaked" that is open but not to be seen, such as one on another
    /// virtual desktop.
    fn is_to_be_seen(window: HWND) -> bool {
        let mut cloaked = 0u32;
        unsafe {
            if IsWindowVisible(window) == 0 {
                return false;
            }
            DwmGetWindowAttribute(window, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        }
        cloaked == 0
    }

    /// All open windows, those in front first.
    fn windows() -> Vec<HWND> {
        unsafe extern "system" fn next(window: HWND, all: LPARAM) -> BOOL {
            (*(all as *mut Vec<HWND>)).push(window);
            TRUE
        }
        let mut all: Vec<HWND> = Vec::new();
        unsafe { EnumWindows(Some(next), &mut all as *mut _ as _) };
        all.retain(|window| is_to_be_seen(*window));
        all
    }

    /// Everything is only asked for and not waited for, so a program that hangs holds up nobody.
    fn place(window: HWND, x: i32, y: i32, size: Option<(i32, i32)>) {
        let (width, height) = size.unwrap_or_default();
        let keep = if size.is_none() { SWP_NOSIZE } else { 0 };
        let how = SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS | keep;
        unsafe { SetWindowPos(window, std::ptr::null_mut(), x, y, width, height, how) };
    }

    /// The place a small window will open at. Windows counts it from the free part of the screen.
    fn opens_at(placement: &WINDOWPLACEMENT) -> Option<(Area, Screen)> {
        let area = Area::from(placement.rcNormalPosition);
        let screen = Screen::at(&area)?;
        let (x, y) = (
            screen.free.left - screen.all.left,
            screen.free.top - screen.all.top,
        );
        let area = Area::new(area.left + x, area.top + y, area.width(), area.height());
        Some((area, screen))
    }

    fn open_later_at(window: HWND, mut placement: WINDOWPLACEMENT, area: &Area, screen: &Screen) {
        let (x, y) = (
            screen.free.left - screen.all.left,
            screen.free.top - screen.all.top,
        );
        placement.rcNormalPosition =
            Area::new(area.left - x, area.top - y, area.width(), area.height()).into();
        placement.showCmd = SW_SHOWMINNOACTIVE as _;
        placement.flags |= WPF_ASYNCWINDOWPLACEMENT;
        unsafe { SetWindowPlacement(window, &placement) };
    }

    /// A window on its way to another screen.
    struct Move {
        window: HWND,
        state: State,
        share: Share,
        to: Screen,
        resizable: bool,
    }

    impl Move {
        fn new(window: HWND, to: Screen) -> Option<Self> {
            let state = state(window);
            let (area, from) = match state {
                State::Small => opens_at(&placement(window)?)?,
                State::Open => {
                    let area = area(window)?;
                    (area, Screen::at(&area)?)
                }
                // Its own size is the one it had before it was made full.
                State::Full => {
                    let (area, _) = opens_at(&placement(window)?)?;
                    (area, Screen::at(&self::area(window)?)?)
                }
            };
            Some(Self {
                window,
                state,
                share: Share::of(&area, &from.free),
                to,
                resizable: unsafe { GetWindowLongW(window, GWL_STYLE) } as u32 & WS_THICKFRAME != 0,
            })
        }

        fn start(&self) {
            let Some(placement) = placement(self.window) else {
                return;
            };
            let normal = Area::from(placement.rcNormalPosition);
            match self.state {
                State::Small => {
                    let (x, y) = self.share.on(&self.to.free, normal.width(), normal.height());
                    let size = self.fitting(normal.width(), normal.height());
                    let area = Area::new(x, y, size.0, size.1);
                    open_later_at(self.window, placement, &area, &self.to);
                }
                State::Open => {
                    if let Some(area) = area(self.window) {
                        let (x, y) = self.share.on(&self.to.free, area.width(), area.height());
                        place(self.window, x, y, None);
                    }
                }
                State::Full => {
                    let (x, y) = self.share.on(&self.to.free, normal.width(), normal.height());
                    unsafe { ShowWindowAsync(self.window, SW_SHOWNOACTIVATE) };
                    place(self.window, x, y, None);
                    unsafe { ShowWindowAsync(self.window, SW_SHOWMAXIMIZED) };
                }
            }
        }

        fn fitting(&self, width: i32, height: i32) -> (i32, i32) {
            if self.resizable {
                (width.min(self.to.free.width()), height.min(self.to.free.height()))
            } else {
                (width, height)
            }
        }

        /// A window may take another size on a screen with other dots, or may have put itself back.
        /// Says whether it stands right.
        fn check(&self) -> bool {
            if self.state != State::Open || state(self.window) != State::Open {
                return true;
            }
            let Some(area) = area(self.window) else {
                return true;
            };
            let (width, height) = self.fitting(area.width(), area.height());
            let (x, y) = self.share.on(&self.to.free, width, height);
            if area == Area::new(x, y, width, height) {
                return true;
            }
            let is_same_size = (width, height) == (area.width(), area.height());
            place(self.window, x, y, (!is_same_size).then_some((width, height)));
            false
        }
    }

    /// Waits until all windows have arrived, half a second at the most.
    fn settle(moves: &[Move]) {
        for _ in 0..5 {
            sleep(Duration::from_millis(100));
            let right = moves.iter().filter(|each| each.check()).count();
            if right == moves.len() {
                break;
            }
        }
    }

    /// Brings every window to this screen. Says how many came and how many stayed away because
    /// they fill a screen of their own.
    pub fn bring(screen: Area) -> (usize, usize) {
        let Some(to) = Screen::at(&screen) else {
            return (0, 0);
        };
        let front = unsafe { GetForegroundWindow() };
        let (mut moves, mut befores, mut order) = (Vec::new(), Vec::new(), Vec::new());
        let (mut stayed, mut found_again) = (0, 0);
        for window in windows() {
            let look = look(window);
            let (Some(area), Some(placement)) = (area(window), placement(window)) else {
                continue;
            };
            if !look.is_window() || area.width() < 2 || area.height() < 2 {
                continue;
            }
            order.push(window);
            let state = state(window);
            let found = match state {
                State::Small => opens_at(&placement),
                _ => Screen::at(&area).map(|screen| (area, screen)),
            };
            let Some((stands, on)) = found else {
                continue;
            };
            if state == State::Open && look.fills(&area, &on.all) {
                stayed += (on != to) as usize;
                continue;
            }
            // Outside of all screens: lost, when it has a place in the taskbar. Else it hides
            // there on purpose.
            let is_lost = stands.inside(&on.all) == 0;
            if is_lost && !look.in_taskbar() {
                continue;
            }
            if on == to && !is_lost {
                continue;
            }
            if let Some(each) = Move::new(window, to) {
                moves.push(each);
                if is_lost {
                    found_again += 1;
                    continue;
                }
                befores.push(Before {
                    window: window as _,
                    process: process(window),
                    state,
                    area,
                    placement,
                    to: to.all,
                });
            }
        }
        // From the back to the front, as each full window comes to the front on its way.
        moves.iter().rev().for_each(Move::start);
        settle(&moves);
        if moves.iter().any(|each| each.state == State::Full) {
            in_order(&order, front);
        }
        let arrived = |before: &Before| {
            let window = before.window as HWND;
            match before.state {
                State::Small => opens_at(&placement(window)?).map(|(_, screen)| screen == to),
                _ => Some(Screen::at(&area(window)?)? == to),
            }
        };
        let count = befores.len();
        befores.retain(|before| arrived(before).unwrap_or(false));
        let moved = befores.len() + found_again;
        let count = count + found_again;
        log::info!("Windows brought to one screen: {moved} of {count}, left alone: {stayed}");
        let mut all = MOVED.lock().unwrap();
        all.retain(|old| is_same(old) && !befores.iter().any(|new| new.window == old.window));
        befores.append(&mut all);
        *all = befores;
        (moved, stayed)
    }

    /// Puts the windows in this order again, the first one in front.
    fn in_order(order: &[HWND], front: HWND) {
        let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
        for window in order.iter().rev() {
            unsafe { SetWindowPos(*window, HWND_TOP, 0, 0, 0, 0, how) };
        }
        if !front.is_null() {
            unsafe { SetForegroundWindow(front) };
        }
    }

    fn is_same(before: &Before) -> bool {
        let window = before.window as HWND;
        unsafe { IsWindow(window) != 0 && process(window) == before.process }
    }

    /// Does what the visitor asks for and says what came of it: the number of the screen, how many
    /// windows came there, how many stayed where they are and how many can go back.
    pub fn follow(wish: Wish, screens: &[Area]) -> Option<String> {
        let number = match wish {
            Wish::Back => return Some(format!("back {}", put_back())),
            Wish::Bring(number) => number,
            Wish::Here => in_use(screens).unwrap_or(0),
        };
        let (moved, stayed) = bring(*screens.get(number)?);
        Some(format!("{number} {moved} {stayed} {}", kept()))
    }

    /// The number of the screen with the window in front: there the visitor clicked last.
    fn in_use(screens: &[Area]) -> Option<usize> {
        let front = unsafe { GetForegroundWindow() };
        let area = Some(front).filter(|window| look(*window).is_window()).and_then(area)?;
        screens.iter().position(|screen| area.is_on(screen))
    }

    /// How many windows could be put back.
    pub fn kept() -> usize {
        let mut all = MOVED.lock().unwrap();
        all.retain(is_same);
        all.len()
    }

    /// Puts all windows back to where they were before. One that somebody has moved on or closed
    /// since then is left alone.
    pub fn put_back() -> usize {
        let befores = std::mem::take(&mut *MOVED.lock().unwrap());
        let front = unsafe { GetForegroundWindow() };
        let order: Vec<HWND> = windows().into_iter().filter(|window| look(*window).is_window()).collect();
        let (mut done, mut was_full) = (0, false);
        let mut open = Vec::new();
        for before in befores.iter().rev().filter(|before| is_same(before)) {
            let window = before.window as HWND;
            let (Some(now), Some(placed)) = (area(window), placement(window)) else {
                continue;
            };
            let state = state(window);
            let on = match state {
                State::Small => opens_at(&placed).map(|(_, screen)| screen.all),
                _ => Screen::at(&now).map(|screen| screen.all),
            };
            if on != Some(before.to) {
                continue;
            }
            done += 1;
            let old = Area::from(before.placement.rcNormalPosition);
            match (before.state, state) {
                (State::Open, State::Open) => open.push((window, before.area)),
                (_, State::Small) => {
                    let mut placement = before.placement;
                    placement.showCmd = SW_SHOWMINNOACTIVE as _;
                    placement.flags |= WPF_ASYNCWINDOWPLACEMENT;
                    unsafe { SetWindowPlacement(window, &placement) };
                }
                (State::Full, _) => unsafe {
                    was_full = true;
                    ShowWindowAsync(window, SW_SHOWNOACTIVATE);
                    place(window, old.left, old.top, None);
                    place(window, old.left, old.top, Some((old.width(), old.height())));
                    ShowWindowAsync(window, SW_SHOWMAXIMIZED);
                },
                (_, now) => {
                    if now == State::Full {
                        unsafe { ShowWindowAsync(window, SW_SHOWNOACTIVATE) };
                    }
                    let area = if before.state == State::Open { before.area } else { old };
                    open.push((window, area));
                }
            }
        }
        // The size after the place: another screen may have other dots.
        for _ in 0..4 {
            let mut right = true;
            for (window, before) in open.iter() {
                if area(*window).map_or(false, |now| now != *before) {
                    right = false;
                    place(*window, before.left, before.top, None);
                    place(*window, before.left, before.top, Some((before.width(), before.height())));
                }
            }
            if right {
                break;
            }
            sleep(Duration::from_millis(100));
        }
        if was_full {
            sleep(Duration::from_millis(100));
            in_order(&order, front);
        }
        log::info!("Windows put back: {done} of {}", befores.len());
        done
    }

    unsafe extern "system" fn heard(
        _: HWINEVENTHOOK,
        event: DWORD,
        window: HWND,
        part: i32,
        child: i32,
        _: DWORD,
        _: DWORD,
    ) {
        // Only whole windows, not their buttons and fields.
        if window.is_null() || part != OBJID_WINDOW || child != CHILDID_SELF {
            return;
        }
        if GetWindowLongW(window, GWL_STYLE) as u32 & WS_CHILD == 0 {
            NEWS.with(|news| news.borrow_mut().push((event, window as _)));
        }
    }

    /// Since the last time that anybody used mouse or keyboard, the visitor included.
    fn since_any_input() -> Duration {
        let mut last = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as _,
            dwTime: 0,
        };
        unsafe {
            if GetLastInputInfo(&mut last) == 0 {
                return Duration::MAX;
            }
            Duration::from_millis(GetTickCount().wrapping_sub(last.dwTime) as _)
        }
    }

    /// The screens of the visitor who used the mouse last, and the pointer's place then. None
    /// while somebody at the computer is working there.
    fn visitors_screens() -> Option<(Vec<Area>, (i32, i32))> {
        let (visit, since, pointer) = crate::input_service::soni_last_visitor()?;
        let screens = {
            let visits = VISITS.lock().unwrap();
            visits.iter().find(|(id, _)| *id == visit)?.1.clone()
        };
        let mut now = winapi::shared::windef::POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut now) };
        let moved = (now.x - pointer.0).abs().max((now.y - pointer.1).abs());
        if is_somebody_there(since_any_input(), since, moved) {
            return None;
        }
        Some((screens, pointer))
    }

    /// In front of the others, but not active: nobody who types just now types into it.
    fn raise(window: HWND) {
        let is_always_on_top = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST != 0;
        if is_always_on_top || unsafe { GetForegroundWindow() } == window {
            return;
        }
        let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS;
        for after in [HWND_TOPMOST, HWND_NOTOPMOST] {
            unsafe { SetWindowPos(window, after, 0, 0, 0, 0, how) };
        }
    }

    /// Moves the window when it stands where the visitor does not see it. Says whether it did.
    fn fetch(window: HWND) -> bool {
        if !is_to_be_seen(window) || state(window) == State::Small {
            return false;
        }
        let (Some(area), look) = (area(window), look(window)) else {
            return false;
        };
        if !look.is_window() || area.width() < 2 || area.height() < 2 {
            return false;
        }
        let Some((screens, pointer)) = visitors_screens() else {
            return false;
        };
        let Some(screen) = wanted(&area, &screens, pointer) else {
            return false;
        };
        let (Some(from), Some(to)) = (Screen::at(&area), Screen::at(&screen)) else {
            return false;
        };
        // One outside of all screens hides there on purpose.
        let fills = state(window) == State::Open && look.fills(&area, &from.all);
        if from == to || fills || area.inside(&from.all) == 0 {
            return false;
        }
        let Some(way) = Move::new(window, to) else {
            return false;
        };
        way.start();
        settle(&[way]);
        raise(window);
        true
    }

    /// Windows asks for the rights of an administrator on a desktop of its own, and nobody tells
    /// about the windows there. So they are looked up as long as it is open. A thread that follows
    /// news cannot go there, this is another one.
    fn follow_to_other_desktop() {
        static THERE: AtomicBool = AtomicBool::new(false);
        if !crate::platform::desktop_changed() || THERE.swap(true, Ordering::SeqCst) {
            return;
        }
        std::thread::spawn(|| {
            crate::platform::try_change_desktop();
            let mut moved: Vec<HWND> = Vec::new();
            while !crate::platform::desktop_changed()
                && ALLOWED.load(Ordering::Relaxed)
                && !VISITS.lock().unwrap().is_empty()
            {
                for window in windows() {
                    // No quarrel with a window that always goes back.
                    let times = moved.iter().filter(|known| **known == window).count();
                    if times < 5 && fetch(window) {
                        moved.push(window);
                    }
                }
                sleep(Duration::from_millis(200));
            }
            THERE.store(false, Ordering::SeqCst);
        });
    }

    /// The window in front, and since when it is hidden or small (false) or closed (true).
    struct Front {
        window: HWND,
        gone: Option<(bool, Instant)>,
    }

    impl Front {
        fn new(window: HWND) -> Self {
            Self { window, gone: None }
        }

        fn look(&mut self) {
            let closed = unsafe { IsWindow(self.window) } == 0;
            let hidden = unsafe { IsWindowVisible(self.window) == 0 || IsIconic(self.window) != 0 };
            self.gone = match self.gone {
                _ if !closed && !hidden => None,
                Some((known, since)) if known == closed => Some((known, since)),
                _ => Some((closed, Instant::now())),
            };
        }

        /// Another window is in front now. When the one before has just been closed or made small,
        /// Windows took the next one in line: no wish of anybody, so that one stays where it is.
        /// A program may hide its window and keep the front until it ends, seconds later.
        fn changes_by_itself(&mut self, window: HWND) -> bool {
            self.look();
            let just_gone = self.gone.map_or(false, |(_, since)| since.elapsed() < NEXT_IN_LINE);
            *self = Self::new(window);
            just_gone
        }
    }

    const NEXT_IN_LINE: Duration = Duration::from_millis(500);

    /// Runs as long as there are visits. Looks at every window that appears or comes to the front.
    fn watch() {
        // A program may choose the place of its window only after showing it.
        const LOOK_AGAIN: [u64; 2] = [300, 1000];
        let mut front = Front::new(unsafe { GetForegroundWindow() });
        let mut later: Vec<(Instant, HWND)> = Vec::new();
        let mut desktop_known = Instant::now();
        let hooks = [EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED].map(|event| {
            let how = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
            unsafe { SetWinEventHook(event, event, std::ptr::null_mut(), Some(heard), 0, 0, how) }
        });
        if hooks.iter().any(|hook| hook.is_null()) {
            log::error!("New windows cannot be followed: {}", std::io::Error::last_os_error());
        }
        loop {
            unsafe {
                MsgWaitForMultipleObjects(0, std::ptr::null(), 0, 100, QS_ALLINPUT);
                let mut message: MSG = std::mem::zeroed();
                while PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&message);
                }
            }
            {
                let visits = VISITS.lock().unwrap();
                if visits.is_empty() {
                    WATCHING.store(false, Ordering::SeqCst);
                    break;
                }
            }
            let news = NEWS.with(|news| std::mem::take(&mut *news.borrow_mut()));
            for (event, window) in news {
                let window = window as HWND;
                let counts = match event {
                    EVENT_SYSTEM_FOREGROUND => !front.changes_by_itself(window),
                    // Another virtual desktop shows all its windows at once.
                    EVENT_OBJECT_UNCLOAKED => window == unsafe { GetForegroundWindow() },
                    _ => true,
                };
                if counts && !later.iter().any(|(_, known)| *known == window) {
                    let now = Instant::now();
                    later.push((now, window));
                    later.extend(LOOK_AGAIN.map(|wait| (now + Duration::from_millis(wait), window)));
                }
            }
            front.look();
            let (due, rest) = later.into_iter().partition(|(at, _)| *at <= Instant::now());
            later = rest;
            if ALLOWED.load(Ordering::Relaxed) {
                for (_, window) in due {
                    fetch(window);
                }
                if desktop_known.elapsed() > Duration::from_millis(300) {
                    follow_to_other_desktop();
                    desktop_known = Instant::now();
                }
            }
        }
        for hook in hooks {
            unsafe { UnhookWinEvent(hook) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: Area = Area { left: 0, top: 0, right: 1280, bottom: 800 };
    const SECOND: Area = Area { left: 1280, top: 0, right: 3200, bottom: 1080 };
    const ABOVE: Area = Area { left: -1024, top: -768, right: 0, bottom: 0 };

    fn program(class: &str) -> Look {
        Look {
            class: class.to_owned(),
            style: Look::FRAME,
            titled: true,
            ..Default::default()
        }
    }

    #[test]
    fn a_window_keeps_its_place_in_proportion() {
        // At the right edge and in the middle of the height, there and here.
        let window = Area::new(1280 + 1920 - 600, 340, 600, 400);
        let share = Share::of(&window, &SECOND);
        assert_eq!(share, Share(1.0, 0.5));
        assert_eq!(share.on(&FIRST, 600, 400), (680, 200));
        // And back again.
        let share = Share::of(&Area::new(680, 200, 600, 400), &FIRST);
        assert_eq!(share.on(&SECOND, 600, 400), (2600, 340));
    }

    #[test]
    fn the_title_bar_never_leaves_the_screen() {
        // Too big for the screen: it begins at the corner.
        assert_eq!(Share(0.7, 0.7).on(&FIRST, 1900, 1000), (0, 0));
        assert_eq!(Share(1.0, 1.0).on(&ABOVE, 300, 200), (-300, -200));
        // A window that was partly outside comes in completely.
        let outside = Area::new(-100, 700, 400, 300);
        assert_eq!(Share::of(&outside, &FIRST), Share(0.0, 1.0));
        // One as big as its screen has no room to stand anywhere else.
        assert_eq!(Share::of(&FIRST, &FIRST), Share(0.0, 0.0));
    }

    #[test]
    fn half_of_a_window_is_enough_to_see_it() {
        assert!(Area::new(1080, 0, 400, 300).is_on(&FIRST));
        assert!(Area::new(1080, 0, 400, 300).is_on(&SECOND));
        assert!(!Area::new(1081, 0, 400, 300).is_on(&FIRST));
        assert!(!Area::new(5000, 5000, 400, 300).is_on(&FIRST));
    }

    #[test]
    fn only_what_a_person_calls_a_window() {
        assert!(program("Notepad").is_window());
        assert!(!program("Shell_TrayWnd").is_window());
        assert!(!program("Windows.UI.Core.CoreWindow").is_window());
        let menu = Look { class: "#32768".to_owned(), ..Default::default() };
        assert!(!menu.is_window());
        let question = Look { class: "#32770".to_owned(), owned: true, ..Default::default() };
        assert!(question.is_window());
        // A question that draws its own frame, and a list that folds out.
        let own_look = Look { class: "Own".to_owned(), owned: true, ..Default::default() };
        assert!(own_look.is_window());
        let list = Look { extra: Look::NEVER_ACTIVE, ..own_look.clone() };
        assert!(!list.is_window());
        let tip = Look { extra: Look::SMALL_TOOL, ..own_look };
        assert!(!tip.is_window());
        // A part of a window, and a picture that lets clicks through such as our drawing.
        let part = Look { style: Look::FRAME | Look::CHILD, ..program("Notepad") };
        assert!(!part.is_window());
        let drawing = Look { extra: Look::CLICKS_GO_THROUGH, ..program("Drawing") };
        assert!(!drawing.is_window());
    }

    #[test]
    fn a_film_keeps_its_screen() {
        let film = Look { style: 0, ..program("Film") };
        assert!(film.fills(&SECOND, &SECOND));
        assert!(film.fills(&Area::new(1272, -8, 1936, 1096), &SECOND));
        assert!(!film.fills(&Area::new(1280, 0, 1920, 1040), &SECOND));
        // With a frame it is an ordinary window, also as big as the screen.
        assert!(!program("Notepad").fills(&SECOND, &SECOND));
    }

    #[test]
    fn somebody_at_the_computer_works_undisturbed() {
        let seconds = Duration::from_secs;
        // The last input came from the visitor.
        assert!(!is_somebody_there(seconds(5), seconds(5), 0));
        assert!(!is_somebody_there(seconds(5), Duration::from_millis(5600), 200));
        // A key or a move after it.
        assert!(is_somebody_there(seconds(5), seconds(30), 0));
        assert!(is_somebody_there(seconds(5), seconds(30), 200));
        // A mouse that trembles, and somebody who has left.
        assert!(!is_somebody_there(seconds(5), seconds(30), 12));
        assert!(!is_somebody_there(seconds(61), seconds(300), 200));
    }

    #[test]
    fn a_window_goes_where_the_visitor_works() {
        let window = Area::new(1500, 100, 400, 300);
        assert_eq!(wanted(&window, &[FIRST], (100, 100)), Some(FIRST));
        assert_eq!(wanted(&window, &[FIRST, ABOVE], (-50, -50)), Some(ABOVE));
        // The pointer stands on a screen that is not on view.
        assert_eq!(wanted(&window, &[FIRST, ABOVE], (1600, 200)), Some(FIRST));
        // To be seen already, or nobody looks.
        assert_eq!(wanted(&window, &[FIRST, SECOND], (100, 100)), None);
        assert_eq!(wanted(&window, &[], (100, 100)), None);
    }

    #[test]
    fn what_the_visitor_asks_for() {
        assert_eq!(wish("2"), Some(Wish::Bring(2)));
        assert_eq!(wish(" back "), Some(Wish::Back));
        assert_eq!(wish("here"), Some(Wish::Here));
        for nothing in ["", "-1", "all", "2 3"] {
            assert_eq!(wish(nothing), None, "{nothing}");
        }
    }
}
