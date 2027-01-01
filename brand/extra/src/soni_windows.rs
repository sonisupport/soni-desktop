//! A visitor mostly looks at one screen of a computer that has several. This part keeps the
//! programs there where the visitor looks:
//!
//! * One press brings all open windows to the screen on view, another one puts them back.
//! * A window that opens during the visit, or comes to the front, on a screen that nobody has on
//!   view moves over to the one that is. Not while somebody at the computer is working there, and
//!   not for a visitor who only watches and has used neither mouse nor keyboard.
//!
//! Only windows with a title bar or a place in the taskbar are touched: no menus, no tips, nothing
//! of Windows itself. A window that fills a whole screen without a frame stays where it is, such
//! as a film, a slide show or the prices on a screen for customers.

use std::time::{Duration, Instant};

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

    /// All of it is on this screen, but for the edge of a window that Windows does not show.
    fn fits(&self, screen: &Self) -> bool {
        const EDGE: i32 = 20;
        self.left >= screen.left - EDGE
            && self.top >= screen.top - EDGE
            && self.right <= screen.right + EDGE
            && self.bottom <= screen.bottom + EDGE
    }

    /// Bigger or smaller than it was, in width and height alike: made for other dots.
    fn is_scaled(&self, old: &Self) -> bool {
        let wide = self.width() as f64 / old.width() as f64;
        let high = self.height() as f64 / old.height() as f64;
        (wide - 1.0).abs() > 0.05 && (wide / high - 1.0).abs() < 0.05
    }
}

/// Where a window stands within its screen, each from 0 (left, top) to 1 (right, bottom). What
/// was in the middle or at the right edge is there on a screen of another size too.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Share(f64, f64);

#[cfg_attr(not(windows), allow(dead_code))]
impl Share {
    const MIDDLE: Self = Self(0.5, 0.5);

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

    /// Parts of Windows itself: the desktop, taskbars, the start menu, the list of Alt+Tab, the
    /// picture of a locked computer, menus and tips.
    const WINDOWS_ITSELF: [&'static str; 21] = [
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
        "LockScreenBackstopFrame",
        "LockScreenControllerProxyWindow",
        "LockScreenInputOcclusionFrame",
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

/// Windows shows its sign-in on the main screen only, all others stay black. So whoever looks at
/// one of those is taken to the main screen, and back again when it is over.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Default)]
struct Locked {
    since: Option<Instant>,
    /// The screens on view before.
    before: Vec<usize>,
    /// Since when the visitor is on the way back there.
    over: Option<Instant>,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Locked {
    /// An app may choose its screens a moment after the visit begins. Later on, whoever goes to
    /// another screen wants to.
    const BEGINS: Duration = Duration::from_secs(10);
    const WAY_BACK: Duration = Duration::from_secs(5);

    /// The screens where new windows belong, and the one to take the visitor to.
    fn look(
        &mut self,
        asks: bool,
        on_view: Vec<usize>,
        main: usize,
        now: Instant,
    ) -> (Vec<usize>, Option<usize>) {
        let only_main = on_view == [main];
        if !asks {
            self.since = None;
            let told = self.over.take();
            let is_late = told.map_or(false, |at| now.duration_since(at) > Self::WAY_BACK);
            if self.before.is_empty() || !only_main || is_late {
                self.before.clear();
                return (on_view, None);
            }
            // New windows already go where the visitor will be in a moment.
            self.over = told.or(Some(now));
            let first = self.before.first().copied().filter(|_| told.is_none());
            return (self.before.clone(), first);
        }
        if self.over.take().is_some() {
            self.before.clear();
        }
        let since = *self.since.get_or_insert(now);
        if !self.before.is_empty() {
            let went_elsewhere = !only_main;
            return (if went_elsewhere { on_view } else { self.before.clone() }, None);
        }
        if on_view.contains(&main) || now.duration_since(since) > Self::BEGINS {
            return (on_view, None);
        }
        self.before = on_view.clone();
        (on_view, Some(main))
    }
}

/// The place that a window is to have, whatever size it takes there.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Copy, Debug)]
enum Goal {
    /// The same share of the free room, on another screen. Some windows can be made smaller for it.
    Share {
        share: Share,
        free: Area,
        resizable: bool,
    },
    /// Exactly where it was before.
    Before(Area),
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Goal {
    fn place(&self, now: &Area) -> Area {
        let (share, free, resizable) = match self {
            Self::Before(area) => return *area,
            Self::Share {
                share,
                free,
                resizable,
            } => (share, free, *resizable),
        };
        let (mut width, mut height) = (now.width(), now.height());
        if resizable {
            width = width.min(free.width());
            height = height.min(free.height());
        }
        let (x, y) = share.on(free, width, height);
        Area::new(x, y, width, height)
    }
}

/// A window that has just been moved. A busy program comes later, and some take their size for a
/// screen with other dots only after a while. Then it would hang over the edge of the screen, so it
/// is looked after for some seconds more.
#[cfg_attr(not(windows), allow(dead_code))]
struct Late {
    goal: Goal,
    /// All of the screen that it goes to.
    screen: Area,
    before: Area,
    /// What was seen of it last, since it came.
    known: Option<Area>,
    since: Instant,
}

/// What is to be done with such a window.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, PartialEq)]
enum Next {
    Wait,
    Place(Area),
    /// Long enough, or somebody has moved it on.
    Done,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Late {
    /// How long a window is waited for, and how long it is looked after once it has come.
    const COMES: Duration = Duration::from_secs(30);
    const STAYS: Duration = Duration::from_secs(3);

    fn new(goal: Goal, screen: Area, before: Area) -> Self {
        Self {
            goal,
            screen,
            before,
            known: None,
            since: Instant::now(),
        }
    }

    fn look(&mut self, now: Area, at: Instant) -> Next {
        let limit = self.known.map_or(Self::COMES, |_| Self::STAYS);
        if at.saturating_duration_since(self.since) > limit {
            return Next::Done;
        }
        let place = self.goal.place(&now);
        let size = |area: &Area| (area.width(), area.height());
        // The old place of a window may begin outside of its screen.
        let is_there = (now.left, now.top) == (place.left, place.top)
            || self.screen.holds((now.left + 30, now.top + 10));
        let next = match self.known {
            _ if now == place => Next::Wait,
            None if now == self.before => return Next::Wait,
            _ if !is_there => return Next::Done,
            // It has come just now, but not to the right place.
            None => Next::Place(place),
            // That was told already.
            Some(known) if known == now => Next::Wait,
            Some(known) if size(&known) == size(&now) => return Next::Done,
            Some(known) if now.is_scaled(&known) || !now.fits(&self.screen) => Next::Place(place),
            // Somebody wants it in another size, such as half of the screen.
            Some(_) => Next::Wait,
        };
        if self.known.is_none() {
            self.since = at;
        }
        self.known = Some(now);
        next
    }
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

    /// A visit that may use mouse and keyboard.
    struct Visit {
        id: i32,
        on_view: Vec<Area>,
        /// Where new windows belong. Not the same while Windows shows its sign-in.
        for_new: Vec<Area>,
        locked: Locked,
    }

    static VISITS: Mutex<Vec<Visit>> = Mutex::new(Vec::new());
    /// The switch in the console. An older console does not have it.
    static ALLOWED: AtomicBool = AtomicBool::new(true);
    /// The window of the sign-in is open, or that of the choices after Ctrl+Alt+Del.
    static SIGN_IN: AtomicBool = AtomicBool::new(false);
    static WATCHING: AtomicBool = AtomicBool::new(false);
    /// Where the windows were that a press brought over, those in front first.
    static MOVED: Mutex<Vec<Before>> = Mutex::new(Vec::new());
    /// Windows that have just been moved, and whether a thread looks after them.
    static LATE: Mutex<Vec<(isize, Late)>> = Mutex::new(Vec::new());
    static LOOKING_AFTER: AtomicBool = AtomicBool::new(false);

    thread_local! {
        /// What Windows told the watching thread: the kind of news and the window.
        static NEWS: RefCell<Vec<(DWORD, isize)>> = RefCell::new(Vec::new());
    }

    pub fn allow(yes: bool) {
        ALLOWED.store(yes, Ordering::Relaxed);
    }

    /// Notes which of all screens this visit has on view. None: it is over, or only watches. Tells
    /// the screen to take the visitor to, if any.
    pub fn on_view(id: i32, numbers: Vec<usize>, all: &[Area]) -> Option<usize> {
        let asks = ALLOWED.load(Ordering::Relaxed)
            && (SIGN_IN.load(Ordering::Relaxed) || crate::platform::is_logon_screen());
        let areas = |numbers: &[usize]| -> Vec<Area> {
            numbers.iter().filter_map(|number| all.get(*number).copied()).collect()
        };
        let mut visits = VISITS.lock().unwrap();
        let known = visits.iter().position(|visit| visit.id == id).map(|at| visits.remove(at));
        let on_view = areas(&numbers);
        if on_view.is_empty() {
            return None;
        }
        let mut locked = known.map(|visit| visit.locked).unwrap_or_default();
        let (for_new, go) = match all.iter().position(|screen| (screen.left, screen.top) == (0, 0)) {
            Some(main) => locked.look(asks, numbers, main, Instant::now()),
            None => (numbers, None),
        };
        visits.push(Visit { id, on_view, for_new: areas(&for_new), locked });
        // Decided under the same lock as the end of the watch, so none gets lost.
        if !WATCHING.swap(true, Ordering::SeqCst) {
            std::thread::spawn(watch);
        }
        go.filter(|number| *number < all.len())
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

    /// The screen that a window is on. For a small one: where it will open.
    fn belongs_to(window: HWND) -> Option<Area> {
        let on = match state(window) {
            State::Small => opens_at(&placement(window)?)?.1,
            _ => Screen::at(&area(window)?)?,
        };
        Some(on.all)
    }

    /// Changes where a small window will open. It stays small.
    fn keep_small(window: HWND, mut placement: WINDOWPLACEMENT) {
        placement.showCmd = SW_SHOWMINNOACTIVE as _;
        placement.flags |= WPF_ASYNCWINDOWPLACEMENT;
        unsafe { SetWindowPlacement(window, &placement) };
    }

    fn open_later_at(window: HWND, mut placement: WINDOWPLACEMENT, area: &Area, screen: &Screen) {
        let (x, y) = (
            screen.free.left - screen.all.left,
            screen.free.top - screen.all.top,
        );
        placement.rcNormalPosition =
            Area::new(area.left - x, area.top - y, area.width(), area.height()).into();
        keep_small(window, placement);
    }

    /// Puts an open window to its place. Says whether it stands there already.
    fn put(window: HWND, now: &Area, goal: &Area) -> bool {
        if now == goal {
            return true;
        }
        let size = (goal.width(), goal.height());
        let is_same_size = size == (now.width(), now.height());
        place(window, goal.left, goal.top, (!is_same_size).then_some(size));
        false
    }

    /// A window on its way to another screen.
    struct Move {
        window: HWND,
        state: State,
        before: Area,
        goal: Goal,
        to: Screen,
    }

    impl Move {
        /// It keeps its place in proportion, unless it is to have another one.
        fn new(window: HWND, to: Screen, at: Option<Share>) -> Option<Self> {
            let state = state(window);
            let (before, from) = match state {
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
            let style = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32;
            Some(Self {
                window,
                state,
                before,
                goal: Goal::Share {
                    share: at.unwrap_or_else(|| Share::of(&before, &from.free)),
                    free: to.free,
                    resizable: style & WS_THICKFRAME != 0,
                },
                to,
            })
        }

        fn start(&self) {
            let Some(placement) = placement(self.window) else {
                return;
            };
            let normal = self.goal.place(&placement.rcNormalPosition.into());
            match self.state {
                State::Small => open_later_at(self.window, placement, &normal, &self.to),
                State::Open => {
                    if let Some(now) = area(self.window) {
                        let goal = self.goal.place(&now);
                        place(self.window, goal.left, goal.top, None);
                    }
                }
                State::Full => {
                    unsafe { ShowWindowAsync(self.window, SW_SHOWNOACTIVATE) };
                    place(self.window, normal.left, normal.top, None);
                    unsafe { ShowWindowAsync(self.window, SW_SHOWMAXIMIZED) };
                }
            }
        }

        /// A window may take another size on a screen with other dots, or may have put itself back.
        /// Says whether it stands right.
        fn check(&self) -> bool {
            let state = state(self.window);
            if self.state == State::Open && state == State::Open {
                return area(self.window)
                    .map_or(true, |now| put(self.window, &now, &self.goal.place(&now)));
            }
            // A full one is open on its way. One that was closed meanwhile keeps nobody waiting.
            let is_on_its_way = self.state == State::Full && state == State::Open;
            !is_on_its_way && belongs_to(self.window).map_or(true, |on| on == self.to.all)
        }

        /// Now and then the first word has no effect on a small window. To say it again does no harm.
        fn again(&self) {
            if self.state == State::Small && state(self.window) == State::Small {
                self.start();
            }
        }

        /// A full or a small one finds its place by itself.
        fn late(&self) -> Option<(isize, Late)> {
            let late = Late::new(self.goal, self.to.all, self.before);
            (self.state == State::Open).then_some((self.window as _, late))
        }
    }

    /// Waits until all windows have arrived, half a second at the most.
    fn settle(moves: &[Move]) {
        for _ in 0..5 {
            sleep(Duration::from_millis(100));
            let late: Vec<&Move> = moves.iter().filter(|each| !each.check()).collect();
            if late.is_empty() {
                break;
            }
            late.into_iter().for_each(Move::again);
        }
    }

    /// Somebody moves it with the mouse just now, or pulls at its edge.
    fn is_in_hand(window: HWND) -> bool {
        unsafe {
            let mut info: GUITHREADINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<GUITHREADINFO>() as _;
            let thread = GetWindowThreadProcessId(window, std::ptr::null_mut());
            GetGUIThreadInfo(thread, &mut info) != 0 && info.flags & GUI_INMOVESIZE != 0
        }
    }

    /// Looks at a window that has just been moved. Says whether to look again.
    fn goes_on((window, late): &mut (isize, Late)) -> bool {
        let window = *window as HWND;
        if state(window) != State::Open || is_in_hand(window) {
            return false;
        }
        let Some(now) = area(window) else {
            return false;
        };
        match late.look(now, Instant::now()) {
            Next::Wait => true,
            Next::Done => false,
            Next::Place(goal) => {
                log::info!("A moved window took its size later, placed again");
                put(window, &now, &goal);
                true
            }
        }
    }

    /// Nobody waits for this: it goes on for some seconds by itself.
    fn look_after(new: Vec<(isize, Late)>) {
        let mut all = LATE.lock().unwrap();
        // Only the last place that a window was sent to counts.
        all.retain(|(window, _)| !new.iter().any(|(other, _)| other == window));
        all.extend(new);
        if all.is_empty() || LOOKING_AFTER.swap(true, Ordering::SeqCst) {
            return;
        }
        std::thread::spawn(|| loop {
            sleep(Duration::from_millis(100));
            let mut all = LATE.lock().unwrap();
            all.retain_mut(goes_on);
            if all.is_empty() {
                // Decided under the same lock, so none gets lost.
                LOOKING_AFTER.store(false, Ordering::SeqCst);
                break;
            }
        });
    }

    /// Brings every window to this screen. Says how many came and how many stayed away because
    /// they fill a screen of their own.
    pub fn bring(screen: Area) -> (usize, usize) {
        let Some(to) = Screen::at(&screen) else {
            return (0, 0);
        };
        let front = unsafe { GetForegroundWindow() };
        let order = in_their_order();
        let (mut moves, mut befores) = (Vec::new(), Vec::new());
        let (mut stayed, mut found_again) = (0, 0);
        let brought = MOVED.lock().unwrap().clone();
        for window in windows() {
            let look = look(window);
            let (Some(area), Some(placement)) = (area(window), placement(window)) else {
                continue;
            };
            if !look.is_window() || area.width() < 2 || area.height() < 2 {
                continue;
            }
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
            if let Some(each) = Move::new(window, to, None) {
                moves.push(each);
                if is_lost {
                    found_again += 1;
                    continue;
                }
                let now = Before {
                    window: window as _,
                    process: process(window),
                    state,
                    area,
                    placement,
                    to: to.all,
                };
                // One that was brought to another screen before goes back to its very first place.
                let first = brought.iter().find(|old| {
                    old.window == now.window && is_same(old) && has_come(old)
                });
                befores.push(first.map_or(now, |old| Before { to: to.all, ..*old }));
            }
        }
        // From the back to the front, as each full window comes to the front on its way.
        moves.iter().rev().for_each(Move::start);
        settle(&moves);
        if moves.iter().any(|each| each.state == State::Full) {
            in_order(&order, front);
        }
        look_after(moves.iter().filter_map(Move::late).collect());
        let come = befores.iter().filter(|before| has_come(before)).count() + found_again;
        let sent = befores.len() + found_again;
        log::info!("Windows brought to one screen: {come} of {sent}, left alone: {stayed}");
        let mut all = MOVED.lock().unwrap();
        all.retain(|old| is_same(old) && !befores.iter().any(|new| new.window == old.window));
        befores.append(&mut all);
        *all = befores;
        // The windows of a busy program come as soon as it answers. None yet does not mean that
        // there was nothing to bring.
        (if come == 0 { sent } else { come }, stayed)
    }

    /// The windows from front to back, with the small lists and bars that belong to them.
    fn in_their_order() -> Vec<HWND> {
        let all = windows();
        let real: Vec<HWND> = all.iter().copied().filter(|window| look(*window).is_window()).collect();
        let counts = |window: &HWND| {
            real.contains(window) || real.contains(&unsafe { GetWindow(*window, GW_OWNER) })
        };
        all.into_iter().filter(counts).collect()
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

    /// It is on the screen that it was brought to. Not there: still on its way, or moved on by
    /// somebody since then.
    fn has_come(before: &Before) -> bool {
        belongs_to(before.window as HWND) == Some(before.to)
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
        all.iter().filter(|before| has_come(before)).count()
    }

    /// Puts all windows back to where they were before. One that somebody has moved on or closed
    /// since then is left alone.
    pub fn put_back() -> usize {
        let befores: Vec<Before> = {
            let mut all = MOVED.lock().unwrap();
            let (here, others) = all.drain(..).filter(is_same).partition(has_come);
            // One that is still on its way can go back later.
            *all = others;
            here
        };
        let front = unsafe { GetForegroundWindow() };
        let order = in_their_order();
        let (mut done, mut was_full) = (0, false);
        let (mut open, mut small) = (Vec::new(), Vec::new());
        for before in befores.iter().rev() {
            let window = before.window as HWND;
            let Some(there) = area(window) else {
                continue;
            };
            let state = state(window);
            done += 1;
            let old = Area::from(before.placement.rcNormalPosition);
            match (before.state, state) {
                (State::Open, State::Open) => open.push((window, before.area, there)),
                (_, State::Small) => small.push((window, before.placement)),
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
                    open.push((window, area, there));
                }
            }
        }
        // The size after the place: another screen may have other dots.
        for _ in 0..4 {
            let mut right = true;
            for (window, before) in small.iter() {
                let goal = Area::from(before.rcNormalPosition);
                let now = placement(*window).map_or(goal, |now| now.rcNormalPosition.into());
                if now != goal && self::state(*window) == State::Small {
                    right = false;
                    keep_small(*window, *before);
                }
            }
            for (window, before, _) in open.iter() {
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
        let late = open.into_iter().filter_map(|(window, before, there)| {
            let screen = Screen::at(&before)?.all;
            Some((window as _, Late::new(Goal::Before(before), screen, there)))
        });
        look_after(late.collect());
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

    /// Which screens of a visit count.
    type Which = fn(&Visit) -> &Vec<Area>;

    /// The screens of the visitor who did something last, and where visitors left the pointer.
    /// None while somebody at the computer is working there.
    fn visitors_screens(which: Which) -> Option<(Vec<Area>, (i32, i32))> {
        let (visitor, since, pointer) = crate::input_service::soni_last_visitor()?;
        let screens = {
            let visits = VISITS.lock().unwrap();
            which(visits.iter().find(|visit| visit.id == visitor)?).clone()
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

    /// Moves the window when it stands where the visitor does not see it. None when it does not.
    fn fetch(window: HWND, which: Which, at: Option<Share>) -> Option<Move> {
        if !is_to_be_seen(window) || state(window) == State::Small {
            return None;
        }
        let (area, look) = (area(window)?, look(window));
        if !look.is_window() || area.width() < 2 || area.height() < 2 {
            return None;
        }
        let (screens, pointer) = visitors_screens(which)?;
        let screen = wanted(&area, &screens, pointer)?;
        let (from, to) = (Screen::at(&area)?, Screen::at(&screen)?);
        // One outside of all screens hides there on purpose.
        let fills = state(window) == State::Open && look.fills(&area, &from.all);
        if from == to || fills || area.inside(&from.all) == 0 {
            return None;
        }
        let way = Move::new(window, to, at)?;
        way.start();
        settle(std::slice::from_ref(&way));
        raise(window);
        Some(way)
    }

    /// Windows asks for the rights of an administrator on a desktop of its own, and nobody tells
    /// about the windows there. So they are looked up as long as it is open. A thread that follows
    /// news cannot go there, this is another one. The sign-in is there too. It fills the main screen
    /// and stays, so the visitor is taken to it.
    fn follow_to_other_desktop() {
        const SIGN_IN_WINDOW: &str = "LogonUI Logon Window";
        static THERE: AtomicBool = AtomicBool::new(false);
        if !crate::platform::desktop_changed() || THERE.swap(true, Ordering::SeqCst) {
            return;
        }
        std::thread::spawn(|| {
            crate::platform::try_change_desktop();
            let (mut moved, mut late): (Vec<HWND>, Vec<_>) = Default::default();
            while !crate::platform::desktop_changed()
                && ALLOWED.load(Ordering::Relaxed)
                && !VISITS.lock().unwrap().is_empty()
            {
                let open = windows();
                let asks = open.iter().any(|window| look(*window).class == SIGN_IN_WINDOW);
                SIGN_IN.store(asks, Ordering::Relaxed);
                for window in open {
                    // No quarrel with a window that always goes back.
                    let times = moved.iter().filter(|known| **known == window).count();
                    // And it may be seen here before Windows has put it in the middle.
                    let middle = Some(Share::MIDDLE);
                    let way = (times < 5).then(|| fetch(window, |visit| &visit.on_view, middle));
                    if let Some(way) = way.flatten() {
                        moved.push(window);
                        late.extend(way.late());
                    }
                }
                late.retain_mut(goes_on);
                sleep(Duration::from_millis(200));
            }
            SIGN_IN.store(false, Ordering::Relaxed);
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
        /// A program may hide its window and keep the front until it ends, seconds later. And after
        /// a question of Windows the same window as before is told again.
        fn changes_by_itself(&mut self, window: HWND) -> bool {
            let is_the_same = self.window == window && self.gone.is_none();
            self.look();
            let just_gone = self.gone.map_or(false, |(_, since)| since.elapsed() < NEXT_IN_LINE);
            *self = Self::new(window);
            is_the_same || just_gone
        }
    }

    const NEXT_IN_LINE: Duration = Duration::from_millis(500);

    /// After the sign-in Windows puts the window in front that was there before the lock. It covers
    /// what came meanwhile, so those come over once more, now in front of it.
    fn fetch_again(came: &[HWND]) {
        let moved: Vec<_> =
            came.iter().filter_map(|window| fetch(*window, |visit| &visit.for_new, None)).collect();
        look_after(moved.iter().filter_map(Move::late).collect());
        let is_covered = !came.contains(&unsafe { GetForegroundWindow() });
        if is_covered && visitors_screens(|visit| &visit.for_new).is_some() {
            came.iter().filter(|window| is_to_be_seen(**window)).for_each(|window| raise(*window));
        }
    }

    /// Runs as long as there are visits. Looks at every window that appears or comes to the front.
    fn watch() {
        // A program may choose the place of its window only after showing it.
        const LOOK_AGAIN: [u64; 2] = [300, 1000];
        // The window from before the lock, in front again so soon after the sign-in, is no news.
        const AFTER_SIGN_IN: Duration = Duration::from_secs(2);
        const IN_PLACE: Duration = Duration::from_millis(300);
        let soon_after = |at: Option<Instant>| at.map_or(false, |at| at.elapsed() < AFTER_SIGN_IN);
        let mut signed_in: Option<Instant> = None;
        // The picture of a locked computer comes before the sign-in, often for hours.
        let (mut is_locked, mut locked) = (false, None);
        // What came since then, and when something may have covered it.
        let mut came: Vec<HWND> = Vec::new();
        let mut covered: Option<Instant> = None;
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
            if SIGN_IN.load(Ordering::Relaxed) {
                signed_in = Some(Instant::now());
            }
            if is_locked || SIGN_IN.load(Ordering::Relaxed) {
                locked = Some(Instant::now());
                covered = locked;
            }
            let (is_back, is_new) = (soon_after(signed_in), soon_after(locked));
            let news = NEWS.with(|news| std::mem::take(&mut *news.borrow_mut()));
            for (event, window) in news {
                let window = window as HWND;
                let counts = match event {
                    EVENT_SYSTEM_FOREGROUND => {
                        if is_new {
                            covered = Some(Instant::now());
                        }
                        !front.changes_by_itself(window) && !is_back
                    }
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
            let (due, rest): (Vec<_>, _) =
                later.into_iter().partition(|(at, _)| *at <= Instant::now());
            later = rest;
            for (_, window) in due.iter().filter(|_| is_new) {
                if is_to_be_seen(*window) && look(*window).is_window() && !came.contains(window) {
                    came.push(*window);
                }
            }
            let in_place = covered.map_or(false, |at| at.elapsed() > IN_PLACE);
            if ALLOWED.load(Ordering::Relaxed) {
                let moved = due
                    .into_iter()
                    .filter_map(|(_, window)| fetch(window, |visit| &visit.for_new, None));
                look_after(moved.filter_map(|way| way.late()).collect());
                if in_place {
                    fetch_again(&came);
                }
                if desktop_known.elapsed() > Duration::from_millis(300) {
                    follow_to_other_desktop();
                    is_locked = crate::platform::is_logon_screen();
                    desktop_known = Instant::now();
                }
            }
            if in_place {
                covered = None;
            }
            // With the switch in the console off nothing tells when the lock is over.
            if !ALLOWED.load(Ordering::Relaxed) || (!is_new && covered.is_none()) {
                came.clear();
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

    #[test]
    fn a_locked_computer_takes_the_visitor_to_the_main_screen_and_back() {
        let mut visit = Locked::default();
        assert_eq!(visit.look(false, vec![2], 0, after(0)), (vec![2], None));
        // Told once. New windows go where the visitor will be again.
        assert_eq!(visit.look(true, vec![2], 0, after(1_000)), (vec![2], Some(0)));
        assert_eq!(visit.look(true, vec![0], 0, after(2_000)), (vec![2], None));
        assert_eq!(visit.look(true, vec![0], 0, after(60_000)), (vec![2], None));
        assert_eq!(visit.look(false, vec![0], 0, after(61_000)), (vec![2], Some(2)));
        assert_eq!(visit.look(false, vec![0], 0, after(61_500)), (vec![2], None));
        assert_eq!(visit.look(false, vec![2], 0, after(62_000)), (vec![2], None));
        // Whoever goes to the main screen now wants to be there.
        assert_eq!(visit.look(false, vec![0], 0, after(62_500)), (vec![0], None));
        // The next time with several on view, and the main screen is not the first one.
        assert_eq!(visit.look(true, vec![0, 2], 1, after(70_000)), (vec![0, 2], Some(1)));
        assert_eq!(visit.look(false, vec![1], 1, after(71_000)), (vec![0, 2], Some(0)));
        assert_eq!(visit.look(false, vec![1], 1, after(75_500)), (vec![0, 2], None));
        // An app that does not go back stays where it is.
        assert_eq!(visit.look(false, vec![1], 1, after(76_500)), (vec![1], None));
        // Locked again on the way back: the visitor arrives at a black screen, and is told again.
        let mut visit = Locked::default();
        assert_eq!(visit.look(true, vec![2], 0, after(0)), (vec![2], Some(0)));
        assert_eq!(visit.look(false, vec![0], 0, after(5_000)), (vec![2], Some(2)));
        assert_eq!(visit.look(true, vec![0], 0, after(5_100)), (vec![0], None));
        assert_eq!(visit.look(true, vec![2], 0, after(5_200)), (vec![2], Some(0)));
    }

    #[test]
    fn who_goes_to_another_screen_of_a_locked_computer_stays_there() {
        let mut visit = Locked::default();
        assert_eq!(visit.look(true, vec![2], 0, after(0)), (vec![2], Some(0)));
        assert_eq!(visit.look(true, vec![1], 0, after(5_000)), (vec![1], None));
        assert_eq!(visit.look(false, vec![1], 0, after(9_000)), (vec![1], None));
        // The choice from last time comes a moment after the visit begins.
        let mut visit = Locked::default();
        assert_eq!(visit.look(true, vec![0], 0, after(0)), (vec![0], None));
        assert_eq!(visit.look(true, vec![1, 2], 0, after(3_000)), (vec![1, 2], Some(0)));
        // Later it is a person who chooses.
        let mut visit = Locked::default();
        assert_eq!(visit.look(true, vec![0, 1], 0, after(0)), (vec![0, 1], None));
        assert_eq!(visit.look(true, vec![1], 0, after(11_000)), (vec![1], None));
        assert_eq!(visit.look(false, vec![1], 0, after(12_000)), (vec![1], None));
        // Nor is anybody moved who opens the main screen together with another one.
        let mut visit = Locked::default();
        assert_eq!(visit.look(true, vec![2], 0, after(0)).1, Some(0));
        assert_eq!(visit.look(true, vec![0, 1], 0, after(4_000)), (vec![0, 1], None));
        assert_eq!(visit.look(false, vec![0, 1], 0, after(5_000)), (vec![0, 1], None));
    }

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
        // What Windows asks goes to the middle, wherever it stands just then.
        assert_eq!(Share::MIDDLE.on(&SECOND, 600, 400), (1940, 340));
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

    /// On the second screen, where everything is one and a half times as big.
    fn on_its_way(window: Area) -> Late {
        let goal = Goal::Share {
            share: Share::of(&window, &ABOVE),
            free: SECOND,
            resizable: true,
        };
        Late::new(goal, SECOND, window)
    }

    fn after(millis: u64) -> Instant {
        Instant::now() + Duration::from_millis(millis)
    }

    #[test]
    fn a_window_that_grows_later_does_not_hang_over_the_edge() {
        // In the lower right corner it would lose its buttons.
        let old = Area::new(-400, -300, 400, 300);
        let mut window = on_its_way(old);
        let (small, big) = (Area::new(2800, 780, 400, 300), Area::new(2800, 780, 600, 450));
        assert_eq!(window.look(small, after(100)), Next::Wait);
        assert_eq!(window.look(small, after(900)), Next::Wait);
        let right = Area::new(2600, 630, 600, 450);
        assert_eq!(window.look(big, after(1000)), Next::Place(right));
        // It takes its time for that as well, and is told only once.
        assert_eq!(window.look(big, after(1100)), Next::Wait);
        assert_eq!(window.look(right, after(1200)), Next::Wait);
        assert_eq!(window.look(right, after(3000)), Next::Wait);
        assert_eq!(window.look(right, after(3200)), Next::Done);
        // Another one only grows wider.
        let mut window = on_its_way(old);
        assert_eq!(window.look(small, after(100)), Next::Wait);
        let wide = Area::new(2800, 780, 700, 300);
        assert_eq!(window.look(wide, after(200)), Next::Place(Area::new(2500, 780, 700, 300)));
    }

    #[test]
    fn a_busy_program_is_waited_for() {
        let old = Area::new(-400, -300, 400, 300);
        let mut window = on_its_way(old);
        assert_eq!(window.look(old, after(20_000)), Next::Wait);
        // Then it does everything at once.
        let (big, right) = (Area::new(2800, 780, 600, 450), Area::new(2600, 630, 600, 450));
        assert_eq!(window.look(big, after(21_000)), Next::Place(right));
        // Another one never comes.
        let mut window = on_its_way(old);
        assert_eq!(window.look(old, after(31_000)), Next::Done);
    }

    #[test]
    fn what_somebody_moves_on_is_left_alone() {
        let seen = || {
            let mut window = on_its_way(Area::new(-400, -300, 400, 300));
            assert_eq!(window.look(Area::new(2800, 780, 400, 300), after(100)), Next::Wait);
            window
        };
        // Pushed aside.
        assert_eq!(seen().look(Area::new(2000, 500, 400, 300), after(200)), Next::Done);
        // On to another screen, where it has another size again.
        assert_eq!(seen().look(Area::new(100, 100, 267, 200), after(200)), Next::Done);
        // Half of the screen: the edge that is not to be seen stands out a little.
        let (half, mut window) = (Area::new(1269, 0, 982, 1019), seen());
        assert_eq!(window.look(half, after(200)), Next::Wait);
        assert_eq!(window.look(half, after(300)), Next::Wait);
    }

    #[test]
    fn a_window_goes_back_to_its_old_size() {
        let old = Area::new(100, 100, 400, 300);
        let mut window = Late::new(Goal::Before(old), FIRST, Area::new(2600, 630, 600, 450));
        assert_eq!(window.look(old, after(100)), Next::Wait);
        // Its program makes it smaller once more for the other dots.
        assert_eq!(window.look(Area::new(100, 100, 267, 200), after(600)), Next::Place(old));
        assert_eq!(window.look(old, after(700)), Next::Wait);
        // The same with one that begins outside of its screen.
        let old = Area::new(-200, -50, 900, 600);
        let mut window = Late::new(Goal::Before(old), FIRST, Area::new(1300, 20, 1350, 900));
        assert_eq!(window.look(old, after(100)), Next::Wait);
        assert_eq!(window.look(Area::new(-200, -50, 600, 400), after(600)), Next::Place(old));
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
