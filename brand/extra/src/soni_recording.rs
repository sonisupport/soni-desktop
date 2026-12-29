//! Records the visits to this computer that the panel wants to have recorded.
//!
//! The panel decides that for every visit. This computer then films what the visitor sees,
//! together with the mouse pointer, and notes when they use the mouse and the keyboard. The
//! film goes to the panel in small parts while the visit lasts. Nothing stays here or on the
//! computer of the visitor, and there is no sound.
//!
//! The threads that serve the visitor only leave something here. They never wait for a film.

mod panel;
mod recorder;

use hbb_common::{log, ResultType};
use panel::{Answer, Panel, Upload};
use recorder::{only_the_end, PointerAt, Recorder, Settings, View};
use scrap::{
    soni_film::{film_size, Picture, Pointer},
    EncodeInput, EncodeYuvFormat,
};
use std::{
    collections::{BTreeMap, HashMap},
    sync::{
        atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering},
        Arc, Mutex, MutexGuard, OnceLock, PoisonError, TryLockError,
    },
    thread::{self, Thread},
    time::{Duration, Instant},
};

// All times without a unit are in milliseconds.

/// A display that changes is copied at most so often.
const COPY: i64 = 200;
/// One that stands still is copied again after this time, in case a change was missed.
const SAME: i64 = 1_000;
/// So long after the last sign of it, a visitor still looks at a display. The thread that
/// films the display for them can wait three seconds when their network is slow.
const STILL_THERE: i64 = 4_000;
/// But when another display has so much newer signs, they have gone there.
const GONE: i64 = 1_500;
/// How often to see whether a visit has ended without a word.
const CHECK: i64 = 5_000;
/// The first picture of a film is awaited in steps of this time.
const FIRST_LOOK: Duration = Duration::from_millis(100);
/// The panel hears of a visit in another way too, and this may take a moment. So many times it
/// is asked again after a second, then only after half a minute.
const SOON: u32 = 12;
/// In seconds. How long to wait after a problem.
const PAUSES: [u64; 5] = [2, 5, 10, 30, 60];
/// So many shapes of the mouse pointer are remembered.
const MAX_SHAPES: usize = 200;
/// The panel shows this next to a film that ends too early.
const NOT_PACKED: &str = "The pictures could not be packed.";

static VISITS: Mutex<Vec<Followed>> = Mutex::new(Vec::new());
static SCREENS: Mutex<Screens> = Mutex::new(Screens::new());
/// How many films are being made now.
static FILMS: AtomicUsize = AtomicUsize::new(0);

/// True while a visit is being filmed.
pub fn is_on() -> bool {
    FILMS.load(Ordering::SeqCst) > 0
}

/// True until the end of the last film has reached the panel.
pub fn is_busy() -> bool {
    is_on() || panel::is_busy()
}

/// Somebody is allowed to see the screen of this computer from now on.
pub fn begin(connection: i32, session: u64) {
    let mut visits = lock(&VISITS);
    visits.retain(|known| !known.visit.over.load(Ordering::SeqCst));
    if visits.iter().any(|known| known.visit.connection == connection) {
        return;
    }
    // The visitor comes back after a break of the network, and the old connection is dead.
    let old = visits.iter().filter(|known| session != 0 && known.visit.session == session);
    old.for_each(Followed::finish);

    let visit = Arc::new(Visit::new(connection, session));
    let theirs = Arc::clone(&visit);
    let thread = thread::Builder::new()
        .name("soni-recording".to_owned())
        .spawn(move || follow(&theirs));
    match thread {
        Ok(thread) => visits.push(Followed {
            visit,
            thread: thread.thread().clone(),
        }),
        Err(err) => log::error!("A visit cannot be recorded: {err}"),
    }
}

/// The visitor has used the mouse or the keyboard.
pub fn input(connection: i32) {
    if is_on() {
        let visits = lock(&VISITS);
        if let Some(known) = visits.iter().find(|known| known.visit.connection == connection) {
            known.visit.input.store(clock(), Ordering::Relaxed);
        }
    }
}

/// The visitor has left.
pub fn end(connection: i32) {
    lock(&VISITS).retain(|known| {
        let stays = known.visit.connection != connection;
        if !stays {
            known.finish();
        }
        stays
    });
}

/// A new picture is on its way to the visitors. `watches` tells whether a visitor looks at
/// this display, and `origin` is where the display begins on the whole desktop.
pub fn picture(
    watches: impl Fn(i32) -> bool,
    display: usize,
    origin: (i32, i32),
    format: &EncodeYuvFormat,
    frame: &EncodeInput,
) {
    if let Ok(data) = frame.yuv() {
        offer(watches, display, origin, format, data, true);
    }
}

/// Nothing has changed on this display since the last picture.
pub fn same_picture(
    watches: impl Fn(i32) -> bool,
    display: usize,
    origin: (i32, i32),
    format: &EncodeYuvFormat,
    data: &[u8],
) {
    offer(watches, display, origin, format, data, false);
}

fn offer(
    watches: impl Fn(i32) -> bool,
    display: usize,
    origin: (i32, i32),
    format: &EncodeYuvFormat,
    data: &[u8],
    new: bool,
) {
    if !is_on() {
        return;
    }
    let now = clock();
    // When the lock is taken just now, the next picture comes soon.
    let wanted = try_lock(&SCREENS).map(|mut all| all.wants(display, now, new, watches));
    let Some(Some(last)) = wanted else {
        return;
    };
    let Some(picture) = Picture::copy_of(format, data) else {
        return;
    };
    let scale = match &last {
        Some(last) if last.picture.size() == picture.size() => last.scale,
        _ => scale_of(display),
    };
    let picture = match last {
        Some(last) if *last.picture == picture => last.picture,
        _ => Arc::new(picture),
    };
    let copy = Copy {
        picture,
        origin,
        scale,
    };
    if let Some(mut all) = try_lock(&SCREENS) {
        all.put(display, now, copy);
    }
}

/// Only on a Mac the desktop counts in bigger points than the picture.
fn scale_of(_display: usize) -> f64 {
    #[cfg(target_os = "macos")]
    {
        let all = scrap::Display::all().unwrap_or_default();
        all.get(_display).map_or(1.0, |display| display.scale())
    }
    #[cfg(not(target_os = "macos"))]
    1.0
}

/// A visit to the screen of this computer. The thread of the film never waits for the ones
/// that serve the visitor, and they never wait for it.
struct Visit {
    connection: i32,
    /// Stays the same when the visitor comes back after a break of the network.
    session: u64,
    /// When the mouse or the keyboard was used last.
    input: AtomicI64,
    over: AtomicBool,
    checked: AtomicI64,
}

struct Followed {
    visit: Arc<Visit>,
    thread: Thread,
}

impl Followed {
    fn finish(&self) {
        self.visit.over.store(true, Ordering::SeqCst);
        self.thread.unpark();
    }
}

impl Visit {
    fn new(connection: i32, session: u64) -> Self {
        Self {
            connection,
            session,
            input: AtomicI64::new(0),
            over: AtomicBool::new(false),
            checked: AtomicI64::new(clock()),
        }
    }

    fn is_over(&self) -> bool {
        let now = clock();
        if now.saturating_sub(self.checked.load(Ordering::Relaxed)) >= CHECK {
            self.checked.store(now, Ordering::Relaxed);
            if !crate::Connection::alive_conns().contains(&self.connection) {
                self.over.store(true, Ordering::SeqCst);
            }
        }
        self.over.load(Ordering::SeqCst)
    }

    /// Waits for this time. False when the visit is over, and then it does not wait any longer.
    fn rest(&self, time: Duration) -> bool {
        let began = Instant::now();
        loop {
            if self.is_over() {
                return false;
            }
            let left = time.saturating_sub(began.elapsed());
            if left.is_zero() {
                return true;
            }
            thread::park_timeout(left.min(Duration::from_millis(CHECK as u64)));
        }
    }
}

/// Stays with a visit from the beginning to the end.
fn follow(visit: &Visit) {
    step_back();
    let mut panel = None;
    let mut unknown = 0;
    let mut problems = 0;
    loop {
        let pause = match ask(visit, &mut panel, &mut unknown) {
            Ok(None) => return,
            Ok(Some(pause)) => {
                problems = 0;
                pause
            }
            Err(err) => {
                if problems == 0 {
                    log::warn!("A visit cannot be recorded just now: {err:#}");
                }
                problems += 1;
                PAUSES[problems.min(PAUSES.len()) - 1]
            }
        };
        if !visit.rest(Duration::from_secs(pause)) {
            return;
        }
    }
}

/// Asks the panel, and makes the film if it wants one. In so many seconds it is time to ask
/// again. Nothing when this computer has no panel.
fn ask(visit: &Visit, panel: &mut Option<Panel>, unknown: &mut u32) -> ResultType<Option<u64>> {
    if panel.is_none() {
        *panel = Panel::find()?;
    }
    let Some(panel) = panel else {
        return Ok(None);
    };
    let answer = panel.ask(visit.connection, visit.session)?;
    Ok(Some(match answer.record.as_str() {
        "yes" => {
            film(visit, panel, answer)?;
            2
        }
        "wait" => {
            *unknown += 1;
            if *unknown <= SOON {
                1
            } else {
                30
            }
        }
        // Somebody may switch the recording on during the visit.
        _ => answer.again_s.clamp(5, 3_600),
    }))
}

/// Makes the film of a visit. It ends with the visit, or when the panel wants no more of it.
fn film(visit: &Visit, panel: &Panel, answer: Answer) -> ResultType<()> {
    let answered = clock();
    let settings = answer.film.within_limits();
    let _on = On::new(visit.connection);
    let mut eye = Eye::new();
    let first = loop {
        match eye.look(visit.connection) {
            Some(view) => break Some(view),
            None if visit.rest(FIRST_LOOK) => (),
            None => break None,
        }
    };

    // The times of the film count from its first picture. After a break of the network the film
    // goes on, and what comes first now also stands for the time of the break.
    let (start, from, size) = if answer.part > 1 {
        let start = answered.saturating_sub(answer.offset_ms.max(answer.until_ms));
        (start, answer.until_ms, (answer.width, answer.height))
    } else {
        let screen = first.as_ref().map_or((0, 0), |view| view.picture.size());
        (clock(), 0, film_size(screen, settings.area))
    };
    let time = move || clock().saturating_sub(start);
    let upload = Upload::start(panel.clone(), answer.key, time)?;
    if first.is_none() {
        upload.send(only_the_end(size, answer.part, from, ""));
        return Ok(());
    }
    let mut recorder = match Recorder::new(settings.clone(), size, answer.part, from) {
        Ok(recorder) => recorder,
        Err(err) => {
            upload.send(only_the_end(size, answer.part, from, NOT_PACKED));
            return Err(err);
        }
    };
    log::info!("A visit is being recorded, {} x {}", size.0, size.1);

    let mut view = first;
    let mut at = from;
    let mut used = start;
    loop {
        let began = Instant::now();
        // If the panel does not answer for hours, the film stands still for a while.
        if upload.has_room() {
            let view = view.take().or_else(|| eye.look(visit.connection));
            match recorder.look(at, view) {
                Ok(Some(part)) => upload.send(part),
                Ok(None) => (),
                Err(err) => {
                    upload.send(recorder.finish(time(), NOT_PACKED));
                    return Err(err);
                }
            }
        }
        let goes_on = visit.rest(rest_after(began.elapsed(), &settings)) && !upload.is_stopped();
        let last = visit.input.load(Ordering::Relaxed);
        at = time();
        if last > used {
            used = last;
            recorder.used(last.saturating_sub(start));
        }
        if !goes_on {
            upload.send(recorder.finish(at, ""));
            return Ok(());
        }
    }
}

/// How long to rest after a look, so that the filming keeps to its share of the processor.
fn rest_after(worked: Duration, settings: &Settings) -> Duration {
    let worked = i64::try_from(worked.as_millis()).unwrap_or(i64::MAX);
    let share = i64::from(settings.share).clamp(1, 100);
    let owed = worked.saturating_mul(100 - share) / share;
    let rest = settings.every_ms.saturating_sub(worked).max(owed);
    Duration::from_millis(rest.clamp(0, 10_000) as u64)
}

/// The filming gives way to everything else on this computer.
fn step_back() {
    #[cfg(windows)]
    unsafe {
        use ::windows::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
        };
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL).ok();
    }
    #[cfg(target_os = "linux")]
    unsafe {
        use hbb_common::libc;
        libc::setpriority(libc::PRIO_PROCESS as _, 0, 5);
    }
    #[cfg(target_os = "macos")]
    unsafe {
        use hbb_common::libc;
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0);
    }
}

/// A film that is being made. Only while there is one, the displays are copied.
struct On(i32);

impl On {
    fn new(film: i32) -> Self {
        lock(&SCREENS).films.push(film);
        FILMS.fetch_add(1, Ordering::SeqCst);
        Self(film)
    }
}

impl Drop for On {
    fn drop(&mut self) {
        FILMS.fetch_sub(1, Ordering::SeqCst);
        lock(&SCREENS).forget(self.0);
    }
}

/// The eye of a film. It sees what the visitor sees.
struct Eye {
    /// The display it saw last.
    display: Option<usize>,
    arrow: Arc<Pointer>,
    shapes: HashMap<u64, Arc<Pointer>>,
}

impl Eye {
    fn new() -> Self {
        Self {
            display: None,
            arrow: Arc::new(Pointer::arrow()),
            shapes: HashMap::new(),
        }
    }

    fn look(&mut self, film: i32) -> Option<View> {
        // The question of Windows for an administrator and the lock screen are on a desktop of
        // their own.
        #[cfg(windows)]
        crate::platform::windows::try_change_desktop();
        let pointer = crate::get_cursor_pos();
        let seen = lock(&SCREENS).seen_by(film, self.display, pointer, clock())?;
        self.display = Some(seen.display);
        let pointer = seen.pointer.filter(|_| !scrap::is_cursor_embedded());
        let pointer = pointer.map(|(x, y)| PointerAt {
            shape: self.shape(),
            x,
            y,
            size: seen.copy.scale,
        });
        Some(View {
            picture: seen.copy.picture,
            pointer,
        })
    }

    /// How the mouse pointer looks now. A hidden one is an arrow in the film, so that everybody
    /// can see where the visitor is.
    fn shape(&mut self) -> Arc<Pointer> {
        // On a Mac only one can ask for the shape, and that is the thread for the visitor.
        if cfg!(target_os = "macos") {
            return self.arrow.clone();
        }
        let Ok(Some(id)) = crate::get_cursor() else {
            return self.arrow.clone();
        };
        if let Some(shape) = self.shapes.get(&id) {
            return shape.clone();
        }
        // It may be the next one already, and then it has another number.
        let (id, shape) = match crate::get_cursor_data(id) {
            Ok(data) => {
                let tip = (data.hotx, data.hoty);
                let shape = Pointer::new(data.width, data.height, tip, data.colors.to_vec());
                (data.id, shape.map_or_else(|| self.arrow.clone(), Arc::new))
            }
            Err(_) => (id, self.arrow.clone()),
        };
        if self.shapes.len() >= MAX_SHAPES {
            self.shapes.clear();
        }
        self.shapes.insert(id, shape.clone());
        shape
    }
}

/// The displays of this computer, as far as the films need them.
struct Screens {
    films: Vec<i32>,
    displays: BTreeMap<usize, Screen>,
}

#[derive(Default)]
struct Screen {
    copy: Option<Copy>,
    copied: i64,
    /// The display has changed after the last copy.
    behind: bool,
    /// Which films look at this display, and the last sign of it.
    films: Vec<(i32, i64)>,
}

#[derive(Clone)]
struct Copy {
    picture: Arc<Picture>,
    /// Where the display begins on the whole desktop.
    origin: (i32, i32),
    /// How many points of the picture one point of the desktop takes.
    scale: f64,
}

struct Seen {
    display: usize,
    copy: Copy,
    /// Where the mouse pointer is in the picture. Nothing when it is on another display.
    pointer: Option<(f64, f64)>,
}

impl Screens {
    const fn new() -> Self {
        Self {
            films: Vec::new(),
            displays: BTreeMap::new(),
        }
    }

    /// Whether a film needs a copy of this display now. Then the last copy comes back, if there
    /// is one.
    fn wants(
        &mut self,
        display: usize,
        now: i64,
        new: bool,
        watches: impl Fn(i32) -> bool,
    ) -> Option<Option<Copy>> {
        let watching: Vec<i32> = self.films.iter().copied().filter(|film| watches(*film)).collect();
        if watching.is_empty() {
            return None;
        }
        let screen = self.displays.entry(display).or_default();
        // After a while without a film the copy is an old one.
        if !screen.films.iter().any(|(_, at)| now.saturating_sub(*at) <= STILL_THERE) {
            screen.copy = None;
        }
        screen.films.retain(|(film, _)| !watching.contains(film));
        screen.films.extend(watching.iter().map(|film| (*film, now)));
        screen.behind |= new;
        let age = now.saturating_sub(screen.copied);
        let wants = screen.copy.is_none() || age >= SAME || (screen.behind && age >= COPY);
        wants.then(|| screen.copy.clone())
    }

    fn put(&mut self, display: usize, now: i64, copy: Copy) {
        // The film may have ended meanwhile.
        if let Some(screen) = self.displays.get_mut(&display) {
            screen.copy = Some(copy);
            screen.copied = now;
            screen.behind = false;
        }
    }

    /// The display that the visitor of this film looks at. When there are several, it is the
    /// one with the mouse pointer, or else the one from before.
    fn seen_by(
        &self,
        film: i32,
        before: Option<usize>,
        pointer: Option<(i32, i32)>,
        now: i64,
    ) -> Option<Seen> {
        let mut signs = Vec::new();
        for (display, screen) in &self.displays {
            let sign = screen.films.iter().find(|(id, _)| *id == film);
            if let (Some((_, at)), Some(copy)) = (sign, &screen.copy) {
                signs.push((*display, *at, copy, copy.place_of(pointer)));
            }
        }
        let newest = signs.iter().map(|(_, at, _, _)| *at).max()?;
        let oldest = newest.saturating_sub(GONE).max(now.saturating_sub(STILL_THERE));
        signs.retain(|(_, at, _, _)| *at >= oldest);
        let (display, _, copy, pointer) = signs
            .iter()
            .find(|(_, _, _, pointer)| pointer.is_some())
            .or_else(|| signs.iter().find(|(display, _, _, _)| Some(*display) == before))
            .or_else(|| signs.first())?;
        Some(Seen {
            display: *display,
            copy: (*copy).clone(),
            pointer: *pointer,
        })
    }

    fn forget(&mut self, film: i32) {
        self.films.retain(|other| *other != film);
        for screen in self.displays.values_mut() {
            screen.films.retain(|(other, _)| *other != film);
        }
        if self.films.is_empty() {
            self.displays.clear();
        }
    }
}

impl Copy {
    /// Where a point of the desktop is in the picture.
    fn place_of(&self, point: Option<(i32, i32)>) -> Option<(f64, f64)> {
        let (x, y) = point?;
        let x = f64::from(x.saturating_sub(self.origin.0)) * self.scale;
        let y = f64::from(y.saturating_sub(self.origin.1)) * self.scale;
        let (width, height) = self.picture.size();
        let inside = x >= 0.0 && y >= 0.0 && x < width as f64 && y < height as f64;
        inside.then_some((x, y))
    }
}

/// The time since the program looked here first. It is never 0.
fn clock() -> i64 {
    static START: OnceLock<Instant> = OnceLock::new();
    let time = START.get_or_init(Instant::now).elapsed().as_millis();
    i64::try_from(time).unwrap_or(i64::MAX).saturating_add(1)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Nothing when another thread has the lock just now.
fn try_lock<T>(mutex: &Mutex<T>) -> Option<MutexGuard<'_, T>> {
    match mutex.try_lock() {
        Ok(guard) => Some(guard),
        Err(TryLockError::Poisoned(guard)) => Some(guard.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scrap::Pixfmt;

    fn copy(size: (usize, usize), origin: (i32, i32)) -> Copy {
        Copy {
            picture: Arc::new(Picture::black(size.0, size.1)),
            origin,
            scale: 1.0,
        }
    }

    fn screens(films: &[i32]) -> Screens {
        Screens {
            films: films.to_vec(),
            ..Screens::new()
        }
    }

    /// Offers a picture the way `offer` does, and tells whether it was copied.
    fn show(all: &mut Screens, display: usize, now: i64, new: bool, visitors: &[i32]) -> bool {
        let wants = all.wants(display, now, new, |film| visitors.contains(&film)).is_some();
        if wants {
            all.put(display, now, copy((800, 600), (display as i32 * 800, 0)));
        }
        wants
    }

    #[test]
    fn only_a_filmed_visitor_makes_copies() {
        let mut all = screens(&[7]);
        assert!(!show(&mut all, 0, 100, true, &[]));
        assert!(!show(&mut all, 0, 100, true, &[5, 6]));
        assert!(all.displays.is_empty());
        assert!(show(&mut all, 0, 100, true, &[5, 7]));
        assert!(all.seen_by(5, None, None, 100).is_none());
        assert!(all.seen_by(7, None, None, 100).is_some());
        all.forget(7);
        assert!(all.displays.is_empty() && all.films.is_empty());
        // The end of a film can come between the question and the copy.
        all.put(0, 100, copy((800, 600), (0, 0)));
        assert!(all.displays.is_empty());
    }

    #[test]
    fn copies_are_made_often_enough_but_not_too_often() {
        let mut all = screens(&[7]);
        // Sixty pictures a second.
        let copies = (0..600).filter(|step| show(&mut all, 0, 1 + step * 16, true, &[7]));
        assert_eq!(copies.count(), 47);
        // A display that stands still.
        let copies = (0..600).filter(|step| show(&mut all, 0, 10_000 + step * 16, false, &[7]));
        assert_eq!(copies.count(), 10);
    }

    #[test]
    fn a_change_right_after_a_copy_is_not_lost() {
        let mut all = screens(&[7]);
        assert!(show(&mut all, 0, 1_000, true, &[7]));
        assert!(!show(&mut all, 0, 1_050, true, &[7]));
        assert!(!show(&mut all, 0, 1_100, false, &[7]));
        assert!(show(&mut all, 0, 1_200, false, &[7]));
        assert!(!show(&mut all, 0, 1_400, false, &[7]));
        // Also when the copy failed.
        assert!(all.wants(0, 1_410, true, |_| true).is_some());
        assert!(show(&mut all, 0, 1_420, false, &[7]));
    }

    #[test]
    fn the_film_goes_where_the_visitor_is() {
        let mut all = screens(&[7, 8]);
        for display in [0, 1, 2] {
            show(&mut all, display, 1_000, true, &[7]);
        }
        show(&mut all, 2, 1_000, true, &[7, 8]);
        let display = |all: &Screens, film, before, pointer, now| {
            all.seen_by(film, before, pointer, now).map(|seen| seen.display)
        };
        // The mouse decides, then the display from before, then the first one.
        assert_eq!(display(&all, 7, Some(2), Some((900, 10)), 1_100), Some(1));
        assert_eq!(display(&all, 7, Some(2), Some((900, 601)), 1_100), Some(2));
        assert_eq!(display(&all, 7, Some(2), None, 1_100), Some(2));
        assert_eq!(display(&all, 7, None, None, 1_100), Some(0));
        assert_eq!(display(&all, 7, Some(5), Some((-1, 0)), 1_100), Some(0));
        assert_eq!(display(&all, 8, None, Some((10, 10)), 1_100), Some(2));
        // They go to the last display.
        for step in 0..200 {
            show(&mut all, 2, 1_000 + step * 16, false, &[7, 8]);
        }
        assert_eq!(display(&all, 7, Some(0), Some((10, 10)), 4_200), Some(2));
        // Nothing comes any more. The network may be slow, but not for ever.
        assert_eq!(display(&all, 7, Some(2), None, 8_100), Some(2));
        assert_eq!(display(&all, 7, Some(2), None, 8_300), None);
    }

    #[test]
    fn an_old_copy_is_not_shown_again() {
        let mut all = screens(&[7]);
        show(&mut all, 0, 1_000, true, &[7]);
        assert!(all.wants(0, 5_000, false, |_| true).unwrap().is_some());
        assert!(all.wants(0, 9_001, false, |_| true).unwrap().is_none());
        assert!(all.seen_by(7, None, None, 9_001).is_none());
        assert!(show(&mut all, 0, 9_010, false, &[7]));
        assert!(all.seen_by(7, None, None, 9_010).is_some());
    }

    #[test]
    fn the_pointer_is_found_in_the_picture() {
        let mut second = copy((2560, 1440), (-1280, 100));
        assert_eq!(second.place_of(Some((-1280, 100))), Some((0.0, 0.0)));
        assert_eq!(second.place_of(Some((1279, 1539))), Some((2559.0, 1439.0)));
        for outside in [(-1281, 100), (0, 99), (1280, 200), (0, 1540), (i32::MIN, i32::MAX)] {
            assert_eq!(second.place_of(Some(outside)), None);
        }
        assert_eq!(second.place_of(None), None);
        // A Mac with a fine display.
        second.scale = 2.0;
        assert_eq!(second.place_of(Some((-1180, 150))), Some((200.0, 100.0)));
        assert_eq!(second.place_of(Some((0, 100))), None);
    }

    #[test]
    fn the_filming_keeps_to_its_share() {
        let settings = Settings::default();
        let rest = |worked| rest_after(Duration::from_millis(worked), &settings).as_millis();
        assert_eq!((rest(0), rest(20), rest(80)), (250, 230, 170));
        // From here on a look every 250 milliseconds would be too much.
        assert_eq!((rest(100), rest(300)), (203, 609));
        assert_eq!(rest(100_000), 10_000);
        let all = Settings { share: 100, ..settings.clone() };
        assert_eq!(rest_after(Duration::from_millis(600), &all), Duration::ZERO);
        let wrong = Settings { share: 0, ..settings };
        assert_eq!(rest_after(Duration::MAX, &wrong).as_secs(), 10);
    }

    #[test]
    fn the_end_of_a_visit_ends_the_rest() {
        let visit = Arc::new(Visit::new(-1, 0));
        assert!(visit.rest(Duration::from_millis(30)));
        let theirs = Arc::clone(&visit);
        let thread = thread::spawn(move || theirs.rest(Duration::from_secs(4)));
        let known = Followed {
            visit,
            thread: thread.thread().clone(),
        };
        let began = Instant::now();
        thread::sleep(Duration::from_millis(50));
        known.finish();
        assert!(!thread.join().unwrap());
        assert!(began.elapsed() < Duration::from_secs(2));
    }

    // The only test that uses what all threads share.
    #[test]
    fn a_film_sees_the_display_of_its_visitor() {
        let (w, h) = (64, 48);
        let format = EncodeYuvFormat {
            pixfmt: Pixfmt::I420,
            w,
            h,
            stride: vec![w, w / 2, w / 2],
            u: w * h,
            v: w * h + w * h / 4,
        };
        let (dark, light) = (vec![50u8; w * h * 3 / 2], vec![200u8; w * h * 3 / 2]);
        let seen = || lock(&SCREENS).seen_by(-7, None, None, clock());
        same_picture(|_| true, 0, (0, 0), &format, &dark);
        assert!(!is_on() && seen().is_none());
        {
            let _on = On::new(-7);
            assert!(is_on() && is_busy() && seen().is_none());
            same_picture(|film| film == -7, 0, (0, 0), &format, &dark);
            let first = seen().unwrap().copy.picture;
            assert_eq!(first.size(), (w, h));
            // The same picture stays the same copy.
            thread::sleep(Duration::from_millis(1_050));
            same_picture(|_| true, 0, (0, 0), &format, &dark);
            assert!(Arc::ptr_eq(&first, &seen().unwrap().copy.picture));
            thread::sleep(Duration::from_millis(250));
            picture(|_| true, 0, (0, 0), &format, &EncodeInput::YUV(&light));
            assert!(*first != *seen().unwrap().copy.picture);
            // Data that does not fit the format does no harm.
            thread::sleep(Duration::from_millis(250));
            picture(|_| true, 0, (0, 0), &format, &EncodeInput::YUV(&light[1..]));
            assert!(seen().is_some());
        }
        assert!(!is_on() && lock(&SCREENS).displays.is_empty());
    }
}
