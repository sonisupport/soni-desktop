//! Drawing on the screen of the computer that is being helped.
//!
//! The visitor shows with a line, an arrow or a box what they mean. The person there sees it on
//! their own screen and goes on working, because the mouse goes right through the window that
//! carries the drawing. The app has that window already, for showing where the mouse of a visitor
//! is (`src/whiteboard`); here it learns to draw.
//!
//! The way of a mark: the visitor's window, then the visit (`soni_orders::DRAW` and a short
//! text), then this computer's service, which asks the console's list whether this visitor may
//! draw, then the see-through window in the session of the person who is signed in. What a
//! visitor sends is checked here first: how long, how many, how far away.

use crate::whiteboard::{self, CustomEvent};
use hbb_common::log;
use serde_derive::{Deserialize, Serialize};
use std::{
    ops::RangeInclusive,
    sync::{
        mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender, TrySendError},
        Mutex, MutexGuard, PoisonError,
    },
    time::{Duration, Instant},
};
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, PixmapMut, Rect, Stroke, Transform,
};

/// The longest text of one packet, the most numbers in it, and how much one visitor may have on
/// the screen at a time.
const LONGEST_TEXT: usize = 16 * 1024;
const MOST_NUMBERS: usize = 400;
const MOST_POINTS: usize = 4000;
const MOST_MARKS: usize = 300;
const FARTHEST: f32 = 100_000.0;
const WIDTHS: RangeInclusive<f32> = 1.0..=40.0;

/// A finished mark stays this long, and then takes this long to fade.
const STAYS: Duration = Duration::from_secs(5);
const FADES: Duration = Duration::from_secs(1);
/// A mark that nobody goes on with for so long is taken as finished.
const FORGOTTEN: Duration = Duration::from_secs(60);

/// Red, yellow, green, blue, black: the same five as in the visitor's window.
const COLORS: [(u8, u8, u8); 5] = [
    (0xE5, 0x26, 0x2A),
    (0xFF, 0xC4, 0x00),
    (0x1E, 0x9E, 0x4A),
    (0x1A, 0x73, 0xE8),
    (0x20, 0x21, 0x24),
];
/// A white rim keeps every color visible on every ground.
const RIM: f32 = 3.0;
const RIM_STRENGTH: f32 = 0.75;
/// The head of an arrow, measured by the width of its line.
const HEAD: f32 = 4.5;

/// So many packets of one visit may wait while the window is opening.
const WAITING: usize = 1000;
/// How long the window may take to come, and how long it is left alone when it did not.
const COMES: Duration = Duration::from_secs(10);
const REST: Duration = Duration::from_secs(30);
/// A window that was closed needs a moment before the next one can open.
const MOMENT: Duration = Duration::from_millis(600);
/// The console has this long to say yes before the visitor hears a no.
const PATIENCE: Duration = Duration::from_secs(10);

/// Which visits may draw, as the console says at every check-in.
static MAY: Mutex<Vec<i32>> = Mutex::new(Vec::new());
/// One pen for each visit that draws. The work is done in a thread of its own, so that a window
/// that opens slowly never holds up the visit.
static PENS: Mutex<Vec<(i32, SyncSender<Packet>)>> = Mutex::new(Vec::new());

fn lock<T>(list: &Mutex<T>) -> MutexGuard<'_, T> {
    list.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Free,
    Line,
    Arrow,
    Box,
    Circle,
}

/// What the visitor's window sends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Packet {
    /// The pencil was taken, or put away again.
    On,
    Off,
    Undo,
    Clear,
    Line(Line),
}

/// A piece of a mark. A freehand line grows by the points in it, every other kind has two points
/// and gets them new each time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub n: u32,
    pub kind: Kind,
    pub color: usize,
    pub width: f32,
    pub at: Vec<f32>,
    #[serde(default)]
    pub end: bool,
    #[serde(default)]
    pub stay: bool,
}

impl Packet {
    /// Reads what a visitor sent. What does not fit is left out.
    pub fn read(text: &str) -> Option<Self> {
        if text.len() > LONGEST_TEXT {
            return None;
        }
        let packet: Self = serde_json::from_str(text).ok()?;
        match &packet {
            Packet::Line(line) if !line.fits() => None,
            _ => Some(packet),
        }
    }
}

impl Line {
    fn fits(&self) -> bool {
        let points = match self.kind {
            // The end of a freehand line may come without a new point.
            Kind::Free => self.at.len() % 2 == 0 && (self.end || !self.at.is_empty()),
            _ => self.at.len() == 4,
        };
        points
            && self.at.len() <= MOST_NUMBERS
            && self.color < COLORS.len()
            && WIDTHS.contains(&self.width)
            && self.at.iter().all(|v| v.is_finite() && v.abs() <= FARTHEST)
    }
}

struct Mark {
    who: String,
    n: u32,
    kind: Kind,
    color: usize,
    width: f32,
    stay: bool,
    points: Vec<(f32, f32)>,
    touched: Instant,
    done: Option<Instant>,
}

/// One piece of a mark's picture.
enum Part {
    Along(Path),
    Filled(Path),
}

/// All marks on the screens of this computer. The window draws them; the service has a board of
/// its own for each visit, so that it knows when nothing is left to see.
#[derive(Default)]
pub struct Board {
    marks: Vec<Mark>,
}

impl Board {
    pub fn take(&mut self, who: &str, packet: &Packet, now: Instant) {
        match packet {
            Packet::On | Packet::Off => {}
            Packet::Undo => {
                if let Some(at) = self.marks.iter().rposition(|mark| mark.who == who) {
                    self.marks.remove(at);
                }
            }
            Packet::Clear => self.clear(who),
            Packet::Line(line) => self.line(who, line, now),
        }
    }

    fn line(&mut self, who: &str, line: &Line, now: Instant) {
        let known = self
            .marks
            .iter()
            .rposition(|mark| mark.who == who && mark.n == line.n);
        if known.is_none() {
            if line.at.is_empty() {
                return;
            }
            if self.marks.iter().filter(|mark| mark.who == who).count() >= MOST_MARKS {
                if let Some(oldest) = self.marks.iter().position(|mark| mark.who == who) {
                    self.marks.remove(oldest);
                }
            }
            self.marks.push(Mark {
                who: who.to_owned(),
                n: line.n,
                kind: line.kind,
                color: line.color,
                width: line.width,
                stay: line.stay,
                points: Vec::new(),
                touched: now,
                done: None,
            });
        }
        let mark = match known {
            Some(at) => self.marks.get_mut(at),
            None => self.marks.last_mut(),
        };
        // Nothing is added to a mark that is finished.
        let Some(mark) = mark.filter(|mark| mark.done.is_none()) else {
            return;
        };
        if mark.kind != Kind::Free {
            mark.points.clear();
        }
        let room = MOST_POINTS.saturating_sub(mark.points.len());
        mark.points
            .extend(line.at.chunks_exact(2).map(|at| (at[0], at[1])).take(room));
        mark.touched = now;
        if line.end {
            mark.done = Some(now);
        }
    }

    pub fn clear(&mut self, who: &str) {
        self.marks.retain(|mark| mark.who != who);
    }

    pub fn is_empty(&self) -> bool {
        self.marks.is_empty()
    }

    /// Takes away what has faded, and says whether something went.
    pub fn tidy(&mut self, now: Instant) -> bool {
        for mark in &mut self.marks {
            if mark.done.is_none() && now.duration_since(mark.touched) >= FORGOTTEN {
                mark.done = Some(now);
            }
        }
        let before = self.marks.len();
        self.marks.retain(|mark| mark.strength(now) > 0.0);
        before != self.marks.len()
    }

    /// When the picture changes although nobody draws, if it does at all.
    pub fn next(&self, now: Instant) -> Option<Instant> {
        self.marks
            .iter()
            .filter(|mark| !mark.stay)
            .map(|mark| match mark.done {
                Some(done) => done + STAYS,
                None => mark.touched + FORGOTTEN,
            })
            .min()
            .map(|at| at.max(now))
    }

    /// Draws everything into a picture whose upper left corner lies at `origin`.
    pub fn draw(&self, picture: &mut PixmapMut, origin: (f32, f32), now: Instant) {
        let place = Transform::from_translate(-origin.0, -origin.1);
        for mark in &self.marks {
            let strength = mark.strength(now);
            let color = COLORS.get(mark.color).copied().unwrap_or(COLORS[0]);
            let parts = mark.parts();
            for (rim, paint) in [
                (RIM, paint((255, 255, 255), RIM_STRENGTH * strength)),
                (0.0, paint(color, strength)),
            ] {
                for part in &parts {
                    match part {
                        Part::Along(path) => {
                            picture.stroke_path(path, &paint, &pen(mark.width + rim), place, None)
                        }
                        Part::Filled(path) => {
                            picture.fill_path(path, &paint, FillRule::Winding, place, None);
                            if rim > 0.0 {
                                picture.stroke_path(path, &paint, &pen(rim), place, None);
                            }
                        }
                    }
                }
            }
        }
    }
}

impl Mark {
    /// One while the mark is fresh, nothing when it has faded.
    fn strength(&self, now: Instant) -> f32 {
        let Some(done) = self.done.filter(|_| !self.stay) else {
            return 1.0;
        };
        let fading = now.duration_since(done).saturating_sub(STAYS);
        (1.0 - fading.as_secs_f32() / FADES.as_secs_f32()).max(0.0)
    }

    fn parts(&self) -> Vec<Part> {
        let (Some(&first), Some(&last)) = (self.points.first(), self.points.last()) else {
            return Vec::new();
        };
        // The mouse was pressed and did not move: a dot.
        if self
            .points
            .iter()
            .all(|at| (at.0 - first.0).abs() < 1.0 && (at.1 - first.1).abs() < 1.0)
        {
            return PathBuilder::from_circle(first.0, first.1, self.width)
                .map(Part::Filled)
                .into_iter()
                .collect();
        }
        let all = Rect::from_ltrb(
            first.0.min(last.0),
            first.1.min(last.1),
            first.0.max(last.0),
            first.1.max(last.1),
        );
        let parts = match self.kind {
            Kind::Free => vec![along(&self.points).map(Part::Along)],
            Kind::Line => vec![along(&[first, last]).map(Part::Along)],
            Kind::Arrow => {
                let (x, y) = (last.0 - first.0, last.1 - first.1);
                let length = x.hypot(y);
                let (x, y) = (x / length, y / length);
                let head = (self.width * HEAD).min(length);
                let neck = (last.0 - x * head, last.1 - y * head);
                let side = head / 2.0;
                let mut tip = PathBuilder::new();
                tip.move_to(last.0, last.1);
                tip.line_to(neck.0 - y * side, neck.1 + x * side);
                tip.line_to(neck.0 + y * side, neck.1 - x * side);
                tip.close();
                let shaft = if length > head {
                    along(&[first, neck])
                } else {
                    None
                };
                vec![shaft.map(Part::Along), tip.finish().map(Part::Filled)]
            }
            Kind::Box => vec![all.map(|all| Part::Along(PathBuilder::from_rect(all)))],
            Kind::Circle => vec![all.and_then(PathBuilder::from_oval).map(Part::Along)],
        };
        parts.into_iter().flatten().collect()
    }
}

/// A line through all points, round where it bends.
fn along(points: &[(f32, f32)]) -> Option<Path> {
    let (first, last) = (points.first()?, points.last()?);
    let mut path = PathBuilder::new();
    path.move_to(first.0, first.1);
    for two in points.windows(2).skip(1) {
        path.quad_to(
            two[0].0,
            two[0].1,
            (two[0].0 + two[1].0) / 2.0,
            (two[0].1 + two[1].1) / 2.0,
        );
    }
    path.line_to(last.0, last.1);
    path.finish()
}

fn pen(width: f32) -> Stroke {
    Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }
}

fn paint((red, green, blue): (u8, u8, u8), strength: f32) -> Paint<'static> {
    let mut paint = Paint::default();
    // The window wants blue first and red last.
    paint.set_color_rgba8(blue, green, red, (strength * 255.0) as u8);
    paint.anti_alias = true;
    paint
}

/// The console's list of the visits that may draw. Whoever is not in it any more loses the pencil
/// at once, and the drawing goes with it.
pub fn allow(visits: Vec<i32>) {
    lock(&PENS).retain(|(visit, _)| visits.contains(visit));
    *lock(&MAY) = visits;
}

fn may(visit: i32) -> bool {
    lock(&MAY).contains(&visit)
}

/// The visitor sent something to draw.
pub fn take(visit: i32, text: &str) {
    if !may(visit) {
        return;
    }
    let Some(packet) = Packet::read(text) else {
        return;
    };
    let mut pens = lock(&PENS);
    let packet = match pens.iter().find(|(of, _)| *of == visit) {
        None => packet,
        Some((_, pen)) => match pen.try_send(packet) {
            Err(TrySendError::Disconnected(packet)) => packet,
            _ => return,
        },
    };
    pens.retain(|(of, _)| *of != visit);
    if !matches!(packet, Packet::On | Packet::Line(_)) {
        return;
    }
    let (pen, paper) = sync_channel(WAITING);
    if pen.try_send(packet).is_ok() {
        pens.push((visit, pen));
        std::thread::spawn(move || work(visit, paper));
    }
}

/// The visit is over: nothing of it stays on the screen.
pub fn gone(visit: i32) {
    lock(&PENS).retain(|(of, _)| *of != visit);
}

/// Hands the marks of one visit to the window, as long as the visit has its pen.
fn work(visit: i32, paper: Receiver<Packet>) {
    let mut sheet = Sheet::new(visit);
    let mut board = Board::default();
    let mut pencil = false;
    loop {
        match paper.recv_timeout(Duration::from_secs(1)) {
            Ok(packet) => {
                let there = match packet {
                    Packet::On | Packet::Line(_) => {
                        pencil = true;
                        sheet.ready()
                    }
                    Packet::Off => {
                        pencil = false;
                        false
                    }
                    _ => sheet.open,
                };
                if there && packet != Packet::On {
                    board.take(&sheet.key, &packet, Instant::now());
                    whiteboard::update_whiteboard(sheet.key.clone(), CustomEvent::Draw(packet));
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        board.tidy(Instant::now());
        // What stays until it is cleared keeps the window open, also without the pencil.
        if !pencil && board.is_empty() {
            sheet.close();
        }
    }
    sheet.close();
}

/// The see-through window, as the service sees it.
struct Sheet {
    key: String,
    open: bool,
    rest: Option<Instant>,
}

impl Sheet {
    fn new(visit: i32) -> Self {
        Self {
            key: format!("{visit}-draw"),
            open: false,
            rest: None,
        }
    }

    /// Opens the window when it is not there, and waits until it listens.
    fn ready(&mut self) -> bool {
        if self.open && whiteboard::is_ready() {
            return true;
        }
        // Nobody is signed in, so there is nobody to show something to.
        if crate::platform::is_prelogin() {
            return false;
        }
        if let Some(until) = self.rest.take() {
            let left = until.saturating_duration_since(Instant::now());
            if left > MOMENT {
                self.rest = Some(until);
                return false;
            }
            std::thread::sleep(left);
        }
        whiteboard::register_whiteboard(self.key.clone());
        self.open = true;
        let start = Instant::now();
        while start.elapsed() < COMES {
            if whiteboard::is_ready() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        log::error!("The window for drawing did not come.");
        self.close();
        self.rest = Some(Instant::now() + REST);
        false
    }

    fn close(&mut self) {
        if self.open {
            self.open = false;
            whiteboard::unregister_whiteboard(self.key.clone());
            self.rest = Some(Instant::now() + MOMENT);
        }
    }
}

/// What the visitor of one visit knows about drawing here.
#[derive(Default)]
pub struct Told {
    since: Option<Instant>,
    may: Option<bool>,
}

impl Told {
    /// The next word for the visitor, when there is one: the console's yes as soon as it is
    /// there, its no only after it had the time to answer.
    pub fn next(&mut self, visit: i32) -> Option<&'static str> {
        self.word(may(visit), Instant::now())
    }

    fn word(&mut self, may: bool, now: Instant) -> Option<&'static str> {
        let since = *self.since.get_or_insert(now);
        let early = !may && self.may.is_none() && now.duration_since(since) < PATIENCE;
        if early || self.may == Some(may) {
            return None;
        }
        self.may = Some(may);
        Some(if may { "yes" } else { "no" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::Pixmap;

    fn mark(n: u32, kind: Kind, at: &[f32], end: bool) -> Packet {
        Packet::Line(Line {
            n,
            kind,
            color: 0,
            width: 5.0,
            at: at.to_vec(),
            end,
            stay: false,
        })
    }

    fn staying(n: u32) -> Packet {
        let Packet::Line(line) = mark(n, Kind::Line, &[0.0, 0.0, 50.0, 0.0], true) else {
            unreachable!()
        };
        Packet::Line(Line { stay: true, ..line })
    }

    fn seconds(seconds: f32) -> Duration {
        Duration::from_secs_f32(seconds)
    }

    /// What a picture of 200 by 120 shows, whose corner lies at -100, -50.
    fn drawn(board: &Board, now: Instant) -> Pixmap {
        let mut picture = Pixmap::new(200, 120).unwrap();
        board.draw(&mut picture.as_mut(), (-100.0, -50.0), now);
        picture
    }

    /// Red, green, blue and strength at a place on the screen.
    fn at(picture: &Pixmap, x: i32, y: i32) -> (u8, u8, u8, u8) {
        let seen = picture.pixel((x + 100) as u32, (y + 50) as u32).unwrap();
        (seen.blue(), seen.green(), seen.red(), seen.alpha())
    }

    const RED: (u8, u8, u8, u8) = (0xE5, 0x26, 0x2A, 0xFF);
    const EMPTY: (u8, u8, u8, u8) = (0, 0, 0, 0);

    #[test]
    fn what_a_visitor_sends_is_read() {
        for (text, packet) in [
            (r#"{"do":"on"}"#, Packet::On),
            (r#"{"do":"off"}"#, Packet::Off),
            (r#"{"do":"undo"}"#, Packet::Undo),
            (r#"{"do":"clear"}"#, Packet::Clear),
        ] {
            assert_eq!(Packet::read(text), Some(packet));
        }
        let text = r#"{"do":"line","n":7,"kind":"arrow","color":3,"width":5,"at":[1,2,3.5,-4],"end":true,"stay":true}"#;
        let line = Line {
            n: 7,
            kind: Kind::Arrow,
            color: 3,
            width: 5.0,
            at: vec![1.0, 2.0, 3.5, -4.0],
            end: true,
            stay: true,
        };
        assert_eq!(Packet::read(text), Some(Packet::Line(line)));
        // The last piece of a freehand line may bring nothing new.
        let text = r#"{"do":"line","n":1,"kind":"free","color":0,"width":4,"at":[],"end":true}"#;
        assert!(Packet::read(text).is_some());
    }

    #[test]
    fn what_does_not_fit_is_left_out() {
        let line = |kind: &str, color: &str, width: &str, at: &str, more: &str| {
            format!(
                r#"{{"do":"line","n":1,"kind":"{kind}","color":{color},"width":{width},"at":[{at}]{more}}}"#
            )
        };
        assert!(Packet::read(&line("free", "0", "5", "1,2", "")).is_some());
        for text in [
            String::new(),
            "on".to_owned(),
            r#"{"do":"dance"}"#.to_owned(),
            line("star", "0", "5", "1,2,3,4", ""),
            line("free", "5", "5", "1,2", ""),
            line("free", "-1", "5", "1,2", ""),
            line("free", "0", "0", "1,2", ""),
            line("free", "0", "41", "1,2", ""),
            line("free", "0", "5", "1,2,3", ""),
            line("free", "0", "5", "", ""),
            line("box", "0", "5", "1,2", ""),
            line("box", "0", "5", "", r#","end":true"#),
            line("line", "0", "5", "1,2,3,4,5,6", ""),
            line("line", "0", "5", "1,2,3,100001", ""),
            line("line", "0", "5", "1,2,3,1e39", ""),
            line("line", "0", "5", "1,2,3,1e999", ""),
        ] {
            assert_eq!(Packet::read(&text), None, "{text}");
        }
        let numbers = |count: usize| vec!["1"; count].join(",");
        assert!(Packet::read(&line("free", "0", "5", &numbers(MOST_NUMBERS), "")).is_some());
        assert!(Packet::read(&line("free", "0", "5", &numbers(MOST_NUMBERS + 2), "")).is_none());
        let long = line("free", "0", "5", "1,2", "") + &" ".repeat(LONGEST_TEXT);
        assert_eq!(Packet::read(&long), None);
    }

    /// The service hands the marks to the window as text.
    #[test]
    fn the_window_gets_what_the_service_sent() {
        for packet in [
            Packet::Undo,
            Packet::Clear,
            staying(4),
            mark(5, Kind::Free, &[1.5, -2.0], false),
        ] {
            let text = serde_json::to_string(&CustomEvent::Draw(packet.clone())).unwrap();
            match serde_json::from_str(&text).unwrap() {
                CustomEvent::Draw(again) => assert_eq!(again, packet),
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn a_freehand_line_grows_and_the_others_are_moved() {
        let now = Instant::now();
        let mut board = Board::default();
        board.take("1-draw", &mark(1, Kind::Free, &[0.0, 0.0, 5.0, 5.0], false), now);
        board.take("1-draw", &mark(1, Kind::Free, &[9.0, 9.0], false), now);
        board.take("1-draw", &mark(2, Kind::Box, &[0.0, 0.0, 5.0, 5.0], false), now);
        board.take("1-draw", &mark(2, Kind::Box, &[0.0, 0.0, 30.0, 20.0], true), now);
        // A finished mark is finished.
        board.take("1-draw", &mark(2, Kind::Box, &[0.0, 0.0, 90.0, 90.0], true), now);
        assert_eq!(board.marks.len(), 2);
        assert_eq!(board.marks[0].points, [(0.0, 0.0), (5.0, 5.0), (9.0, 9.0)]);
        assert_eq!(board.marks[0].done, None);
        assert_eq!(board.marks[1].points, [(0.0, 0.0), (30.0, 20.0)]);
        assert_eq!(board.marks[1].done, Some(now));
        // The same number from another visitor is another mark.
        board.take("2-draw", &mark(1, Kind::Free, &[1.0, 1.0], false), now);
        assert_eq!(board.marks.len(), 3);
        // The end of a line that nobody knows is no mark.
        board.take("2-draw", &mark(8, Kind::Free, &[], true), now);
        assert_eq!(board.marks.len(), 3);
    }

    #[test]
    fn everybody_takes_back_only_what_is_their_own() {
        let now = Instant::now();
        let mut board = Board::default();
        for who in ["1-draw", "2-draw"] {
            for n in 1..=3 {
                board.take(who, &staying(n), now);
            }
        }
        board.take("1-draw", &Packet::Undo, now);
        let left = |board: &Board, who: &str| -> Vec<u32> {
            board.marks.iter().filter(|m| m.who == who).map(|m| m.n).collect()
        };
        assert_eq!(left(&board, "1-draw"), [1, 2]);
        assert_eq!(left(&board, "2-draw"), [1, 2, 3]);
        board.take("2-draw", &Packet::Clear, now);
        assert_eq!(left(&board, "1-draw"), [1, 2]);
        assert_eq!(left(&board, "2-draw"), [0u32; 0]);
        for _ in 0..5 {
            board.take("1-draw", &Packet::Undo, now);
        }
        assert!(board.is_empty());
    }

    #[test]
    fn a_mark_fades_or_stays() {
        let now = Instant::now();
        let mut board = Board::default();
        board.take("1-draw", &mark(1, Kind::Line, &[0.0, 0.0, 50.0, 0.0], true), now);
        assert_eq!(board.next(now), Some(now + STAYS));
        assert!(!board.tidy(now + STAYS));
        assert_eq!(at(&drawn(&board, now + STAYS), 20, 0), RED);
        // Half of it is gone in the middle of the fading, and it is drawn again at once.
        let half = now + STAYS + FADES / 2;
        assert_eq!(board.next(half), Some(half));
        let strength = at(&drawn(&board, half), 20, 0).3;
        assert!((150..=180).contains(&strength), "{strength}");
        assert!(board.tidy(now + STAYS + FADES));
        assert!(board.is_empty());
        assert_eq!(board.next(now), None);

        board.take("1-draw", &staying(2), now);
        assert_eq!(board.next(now), None);
        assert!(!board.tidy(now + seconds(3600.0)));
        assert_eq!(at(&drawn(&board, now + seconds(3600.0)), 20, 0), RED);
    }

    #[test]
    fn a_mark_without_an_end_does_not_stay_for_ever() {
        let now = Instant::now();
        let mut board = Board::default();
        board.take("1-draw", &mark(1, Kind::Free, &[0.0, 0.0], false), now);
        assert_eq!(board.next(now), Some(now + FORGOTTEN));
        assert!(!board.tidy(now + FORGOTTEN - seconds(0.1)));
        assert!(!board.is_empty());
        board.tidy(now + FORGOTTEN);
        assert_eq!(board.marks[0].done, Some(now + FORGOTTEN));
        assert!(board.tidy(now + FORGOTTEN + STAYS + FADES));
    }

    #[test]
    fn nobody_fills_the_memory() {
        let now = Instant::now();
        let mut board = Board::default();
        for n in 0..MOST_MARKS as u32 + 10 {
            board.take("1-draw", &staying(n), now);
        }
        board.take("2-draw", &staying(1), now);
        assert_eq!(board.marks.len(), MOST_MARKS + 1);
        assert_eq!(board.marks[0].n, 10);
        let mut board = Board::default();
        for _ in 0..MOST_POINTS / 100 {
            board.take("1-draw", &mark(1, Kind::Free, &[1.0; 400], false), now);
        }
        assert_eq!(board.marks[0].points.len(), MOST_POINTS);
    }

    #[test]
    fn every_kind_is_drawn_in_its_place() {
        let now = Instant::now();
        let picture = |kind, at: &[f32]| {
            let mut board = Board::default();
            board.take("1-draw", &mark(1, kind, at, true), now);
            drawn(&board, now)
        };
        // A box from the left and upper side of zero to the other.
        let seen = picture(Kind::Box, &[-60.0, -20.0, 20.0, 30.0]);
        for (x, y) in [(-20, -20), (-20, 30), (-60, 0), (20, 0)] {
            assert_eq!(at(&seen, x, y), RED, "{x} {y}");
        }
        for (x, y) in [(-20, 0), (-20, -30), (40, 0), (-20, 40)] {
            assert_eq!(at(&seen, x, y), EMPTY, "{x} {y}");
        }
        // Beside the color runs the white rim.
        let (red, green, blue, strength) = at(&seen, -20, -24);
        assert!(red == green && green == blue && (180..=200).contains(&strength));

        // It does not matter where the person began.
        assert_eq!(seen.data(), picture(Kind::Box, &[20.0, 30.0, -60.0, -20.0]).data());

        let seen = picture(Kind::Circle, &[-60.0, -20.0, 20.0, 30.0]);
        for (x, y) in [(-20, -20), (-20, 30), (-60, 5), (20, 5)] {
            assert_eq!(at(&seen, x, y), RED, "{x} {y}");
        }
        assert_eq!(at(&seen, -20, 5), EMPTY);
        assert_eq!(at(&seen, -59, -19), EMPTY);

        let seen = picture(Kind::Line, &[-60.0, 0.0, 60.0, 0.0]);
        assert_eq!(at(&seen, 0, 0), RED);
        assert_eq!(at(&seen, 50, 8), EMPTY);

        // The arrow has its head where the mouse was let go.
        let seen = picture(Kind::Arrow, &[-60.0, 0.0, 60.0, 0.0]);
        for (x, y) in [(0, 0), (57, 0), (40, 8), (40, -8)] {
            assert_eq!(at(&seen, x, y), RED, "{x} {y}");
        }
        assert_eq!(at(&seen, -57, 8), EMPTY);
        assert_eq!(at(&seen, 65, 0), EMPTY);

        let seen = picture(Kind::Free, &[-60.0, 0.0, 0.0, 0.0, 0.0, 40.0]);
        assert_eq!(at(&seen, -40, 0), RED);
        assert_eq!(at(&seen, 0, 38), RED);
        assert_eq!(at(&seen, -40, 38), EMPTY);
    }

    #[test]
    fn a_click_leaves_a_dot() {
        let now = Instant::now();
        for (kind, places) in [
            (Kind::Free, vec![10.0, 10.0]),
            (Kind::Arrow, vec![10.0, 10.0, 10.0, 10.0]),
            (Kind::Box, vec![10.0, 10.0, 10.5, 10.5]),
        ] {
            let mut board = Board::default();
            board.take("1-draw", &mark(1, kind, &places, true), now);
            let seen = drawn(&board, now);
            assert_eq!(at(&seen, 10, 10), RED, "{kind:?}");
            assert_eq!(at(&seen, 13, 10), RED, "{kind:?}");
            assert_eq!(at(&seen, 20, 10), EMPTY, "{kind:?}");
        }
    }

    /// Straight up, straight across, or shorter than its head: nothing may be missing.
    #[test]
    fn thin_and_short_marks_are_seen() {
        let now = Instant::now();
        for kind in [Kind::Line, Kind::Arrow, Kind::Box, Kind::Circle, Kind::Free] {
            for places in [
                [0.0, 0.0, 0.0, 40.0],
                [0.0, 0.0, 40.0, 0.0],
                [0.0, 0.0, 3.0, 0.0],
                [0.0, 0.0, -2.0, -2.0],
            ] {
                let mut board = Board::default();
                board.take("1-draw", &mark(1, kind, &places, true), now);
                let seen = drawn(&board, now);
                assert!(
                    seen.pixels().iter().any(|p| p.alpha() == 255),
                    "{kind:?} {places:?}"
                );
            }
        }
    }

    #[test]
    fn the_visitor_hears_yes_at_once_and_no_after_a_while() {
        let now = Instant::now();
        let mut told = Told::default();
        assert_eq!(told.word(false, now), None);
        assert_eq!(told.word(false, now + seconds(9.0)), None);
        assert_eq!(told.word(true, now + seconds(9.5)), Some("yes"));
        assert_eq!(told.word(true, now + seconds(20.0)), None);
        // Taken away in the console: that is said at once.
        assert_eq!(told.word(false, now + seconds(21.0)), Some("no"));
        assert_eq!(told.word(false, now + seconds(22.0)), None);
        assert_eq!(told.word(true, now + seconds(23.0)), Some("yes"));

        let mut told = Told::default();
        assert_eq!(told.word(false, now), None);
        assert_eq!(told.word(false, now + PATIENCE), Some("no"));
        assert_eq!(told.word(false, now + PATIENCE * 2), None);
    }
}
