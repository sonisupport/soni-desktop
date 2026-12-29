//! Makes a film out of looks at the screen, in parts that are ready for the panel.
//!
//! It knows neither the clock nor the network. All times come from outside and count in
//! milliseconds since the start of the film.

use hbb_common::{bail, log, ResultType};
use scrap::soni_film::{Canvas, Film, Packet, Packing, Picture, Pointer};
use serde_derive::{Deserialize, Serialize};
use std::sync::Arc;

/// Every part begins with these signs.
const SIGNS: &[u8; 8] = b"SONIREC1";
/// The film ends when packing fails so often without a good picture in between.
const MAX_PROBLEMS: u32 = 5;
/// A changed screen does not wait longer than this, however big the film already is.
const LONGEST_WAIT: i64 = 5_000;
/// So many points a picture of a film has at most.
const MOST: usize = 3840 * 2160;

/// How a film is made. The panel sends these numbers, so that they can be changed without a
/// new version of the app.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The time from one look at the screen to the next, in milliseconds.
    pub every_ms: i64,
    /// How many points a picture may have. A bigger screen is made smaller.
    pub area: usize,
    /// 0 is the best picture, 63 the smallest film.
    pub level: u32,
    /// 4 is thorough, 9 is quick.
    pub speed: i32,
    pub threads: u32,
    /// What the film may take while everything moves, and how much it can save up in calm times.
    pub bits_a_second: i64,
    pub reserve_bits: i64,
    /// A part is full after this time or with this many bytes.
    pub part_ms: i64,
    pub part_bytes: usize,
    /// A player can only begin at a key picture. One comes when both are reached.
    pub key_ms: i64,
    pub key_pictures: u32,
    /// How much of one processor core the filming may take, in percent.
    pub share: u32,
    /// Mouse and keyboard count as used in between when they rest for less than this.
    pub pause_ms: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            every_ms: 250,
            area: 1920 * 1080,
            level: 46,
            speed: 5,
            threads: 1,
            bits_a_second: 400_000,
            reserve_bits: 4_000_000,
            part_ms: 15_000,
            part_bytes: 4_000_000,
            key_ms: 60_000,
            key_pictures: 100,
            share: 33,
            pause_ms: 5_000,
        }
    }
}

impl Settings {
    /// A wrong number in the panel must not harm this computer.
    pub fn within_limits(self) -> Self {
        Self {
            every_ms: self.every_ms.clamp(100, 5_000),
            area: self.area.clamp(640 * 360, MOST),
            level: self.level.min(63),
            speed: self.speed.clamp(4, 9),
            threads: self.threads.clamp(1, 4),
            bits_a_second: self.bits_a_second.clamp(50_000, 10_000_000),
            reserve_bits: self.reserve_bits.clamp(500_000, 100_000_000),
            part_ms: self.part_ms.clamp(5_000, 60_000),
            part_bytes: self.part_bytes.clamp(200_000, 16_000_000),
            key_ms: self.key_ms.clamp(5_000, 600_000),
            key_pictures: self.key_pictures.clamp(1, 1_000),
            share: self.share.clamp(5, 100),
            pause_ms: self.pause_ms.clamp(1_000, 60_000),
        }
    }

    fn packing(&self) -> Packing {
        Packing {
            level: self.level,
            speed: self.speed,
            threads: self.threads,
        }
    }
}

/// Where the mouse pointer is on the screen, and how it looks.
#[derive(Clone, Debug, PartialEq)]
pub struct PointerAt {
    pub shape: Arc<Pointer>,
    /// In points of the picture.
    pub x: f64,
    pub y: f64,
    /// How many points of the picture one point of the shape takes.
    pub size: f64,
}

/// What the visitor sees at one moment.
#[derive(Clone, Debug)]
pub struct View {
    pub picture: Arc<Picture>,
    pub pointer: Option<PointerAt>,
}

pub struct Recorder {
    settings: Settings,
    canvas: Canvas,
    film: Film,
    /// What is on the canvas now.
    screen: Option<Arc<Picture>>,
    pointer: Option<PointerAt>,
    /// The canvas may have something that the film does not have yet.
    touched: bool,
    /// The last picture of the film. It waits in `held`, because only the next one tells how
    /// long it was there.
    filmed: Picture,
    held: Option<(i64, Packet)>,
    /// The encoder is new and needs a picture that stands on its own.
    fresh: bool,
    key_at: i64,
    since_key: u32,
    problems: u32,
    budget: Budget,
    part: Part,
}

impl Recorder {
    /// A film of this size. `number` is the first part it makes, and `from` is where it begins.
    pub fn new(
        settings: Settings,
        size: (usize, usize),
        number: u32,
        from: i64,
    ) -> ResultType<Self> {
        if size.0.saturating_mul(size.1) > MOST {
            bail!("A film cannot be {} x {}", size.0, size.1);
        }
        Ok(Self {
            canvas: Canvas::new(size),
            film: Film::new(size, settings.packing())?,
            screen: None,
            pointer: None,
            touched: true,
            filmed: Picture::black(0, 0),
            held: None,
            fresh: true,
            key_at: from,
            since_key: 0,
            problems: 0,
            budget: Budget::new(&settings, from),
            part: Part::new(size, number, from),
            settings,
        })
    }

    /// The visitor has used the mouse or the keyboard.
    pub fn used(&mut self, at: i64) {
        self.part.used(at, self.settings.pause_ms);
    }

    /// Takes what the visitor sees into the film, when it is something new. Without a view the
    /// last one stays. A part comes back when it is full.
    pub fn look(&mut self, at: i64, view: Option<View>) -> ResultType<Option<Vec<u8>>> {
        let at = self.after_the_last(at);
        if let Some(View { picture, pointer }) = view {
            let known = self.screen.as_ref().map_or(false, |last| Arc::ptr_eq(last, &picture));
            if !known {
                self.canvas.show(&picture)?;
                self.screen = Some(picture);
                self.touched = true;
            }
            if self.pointer != pointer {
                self.pointer = pointer;
                self.touched = true;
            }
        }

        // The next part begins with a picture, also when nothing has moved.
        let full = self.held.is_some() && self.part.is_full(at, &self.settings);
        if !full && !(self.touched && self.budget.allows(at)) {
            return Ok(None);
        }
        let pointer = self.pointer.as_ref();
        let picture = self.canvas.with(pointer.map(|p| (&*p.shape, p.x, p.y, p.size)));
        let new = self.held.is_none() || *picture != self.filmed;
        if !full && !new {
            self.touched = false;
            return Ok(None);
        }
        let key = self.fresh
            || (self.since_key >= self.settings.key_pictures
                && at.saturating_sub(self.key_at) >= self.settings.key_ms);
        let packet = match self.film.add(picture, at, key) {
            Ok(packet) => packet,
            Err(err) => {
                self.problems += 1;
                if self.problems >= MAX_PROBLEMS {
                    return Err(err.into());
                }
                log::warn!("A picture could not be packed, the encoder starts again: {err}");
                self.film = Film::new(self.canvas.size(), self.settings.packing())?;
                self.fresh = true;
                return Ok(None);
            }
        };
        if new {
            self.filmed = picture.clone();
        }
        self.touched = false;
        self.problems = 0;
        self.fresh = false;
        if packet.key {
            self.key_at = at;
            self.since_key = 0;
        }
        self.since_key = self.since_key.saturating_add(1);
        self.budget.spend(at, packet.data.len());

        if let Some((from, last)) = self.held.replace((at, packet)) {
            self.part.add(from, at, &last);
        }
        Ok(full.then(|| self.part.close(at, None)))
    }

    /// The last part. `why` is empty when the visit just ended.
    pub fn finish(mut self, at: i64, why: &str) -> Vec<u8> {
        let at = self.after_the_last(at);
        if let Some((from, last)) = self.held.take() {
            self.part.add(from, at, &last);
        }
        self.part.close(at, Some(why))
    }

    fn after_the_last(&self, at: i64) -> i64 {
        let last = self.held.as_ref().map_or(self.part.from, |(from, _)| from + 1);
        at.max(last)
    }
}

/// The last part of a film that has no more pictures.
pub fn only_the_end(size: (usize, usize), number: u32, at: i64, why: &str) -> Vec<u8> {
    Part::new(size, number, at).close(at, Some(why))
}

/// Keeps the film small when everything moves all the time, for example in a video.
struct Budget {
    a_second: i64,
    reserve: i64,
    /// Below zero the film has to wait.
    left: i64,
    at: i64,
    last_picture: i64,
}

impl Budget {
    fn new(settings: &Settings, at: i64) -> Self {
        Self {
            a_second: settings.bits_a_second,
            reserve: settings.reserve_bits,
            left: settings.reserve_bits,
            at,
            last_picture: at,
        }
    }

    fn allows(&mut self, at: i64) -> bool {
        let time = at.saturating_sub(self.at).max(0);
        let more = time.saturating_mul(self.a_second) / 1_000;
        self.at = self.at.max(at);
        self.left = self.left.saturating_add(more).min(self.reserve);
        self.left > 0 || at.saturating_sub(self.last_picture) >= LONGEST_WAIT
    }

    fn spend(&mut self, at: i64, bytes: usize) {
        let bits = i64::try_from(bytes).unwrap_or(i64::MAX).saturating_mul(8);
        self.left = self.left.saturating_sub(bits).max(-self.reserve);
        self.last_picture = at;
    }
}

/// What stands at the beginning of a part.
#[derive(Serialize)]
struct Head<'a> {
    part: u32,
    width: usize,
    height: usize,
    /// The part begins and ends here. The next one goes on without a gap.
    from_ms: i64,
    until_ms: i64,
    /// From when to when the mouse and the keyboard were used.
    active: &'a [(i64, i64)],
    end: bool,
    why: &'a str,
}

/// The part that is being filled.
struct Part {
    size: (usize, usize),
    number: u32,
    from: i64,
    pictures: Vec<u8>,
    active: Vec<(i64, i64)>,
    last_use: Option<i64>,
}

impl Part {
    fn new(size: (usize, usize), number: u32, from: i64) -> Self {
        Self {
            size,
            number,
            from,
            pictures: Vec::new(),
            active: Vec::new(),
            last_use: None,
        }
    }

    fn is_full(&self, at: i64, settings: &Settings) -> bool {
        at.saturating_sub(self.from) >= settings.part_ms
            || self.pictures.len() >= settings.part_bytes
    }

    fn used(&mut self, at: i64, pause: i64) {
        let last = self.last_use.map_or(at, |last| last.max(at));
        // A short rest is no break. This also holds over the border of two parts.
        let from = self.last_use.filter(|last| at.saturating_sub(*last) < pause);
        match (from, self.active.last_mut()) {
            (Some(_), Some(open)) => open.1 = last,
            (from, _) => self.active.push((from.unwrap_or(at), last)),
        }
        self.last_use = Some(last);
    }

    /// Every picture has: 1 when it stands on its own, its time, how long it stays, how many
    /// bytes it has, and the bytes.
    fn add(&mut self, from: i64, until: i64, packet: &Packet) {
        self.pictures.push(u8::from(packet.key));
        for number in [from, until - from, packet.data.len() as i64] {
            self.pictures.extend_from_slice(&short(number).to_le_bytes());
        }
        self.pictures.extend_from_slice(&packet.data);
    }

    /// Hands out the part, and the next one begins. `end` tells why the film ends here.
    fn close(&mut self, until: i64, end: Option<&str>) -> Vec<u8> {
        let head = Head {
            part: self.number,
            width: self.size.0,
            height: self.size.1,
            from_ms: self.from,
            until_ms: until,
            active: &self.active,
            end: end.is_some(),
            why: end.unwrap_or_default(),
        };
        let head = serde_json::to_vec(&head).unwrap_or_default();
        let length = short(head.len() as i64).to_le_bytes();
        let part = [&SIGNS[..], &length, &head, &self.pictures].concat();
        self.pictures.clear();
        self.active.clear();
        self.number = self.number.saturating_add(1);
        self.from = until;
        part
    }
}

fn short(number: i64) -> u32 {
    u32::try_from(number.max(0)).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hbb_common::rand::{rngs::StdRng, Rng, SeedableRng};
    use serde_json::Value;

    const SIZE: (usize, usize) = (320, 180);

    struct Shown {
        key: bool,
        at: i64,
        time: i64,
        bytes: usize,
    }

    /// Reads a part the way the panel does.
    fn read(part: &[u8]) -> (Value, Vec<Shown>) {
        let number = |at: usize| {
            i64::from(u32::from_le_bytes([part[at], part[at + 1], part[at + 2], part[at + 3]]))
        };
        assert_eq!(&part[..8], b"SONIREC1");
        let mut at = 12 + number(8) as usize;
        let head = serde_json::from_slice(&part[12..at]).unwrap();
        let mut pictures = Vec::new();
        while at < part.len() {
            let bytes = number(at + 9) as usize;
            pictures.push(Shown {
                key: part[at] == 1,
                at: number(at + 1),
                time: number(at + 5),
                bytes,
            });
            at += 13 + bytes;
        }
        assert_eq!(at, part.len());
        (head, pictures)
    }

    fn quick() -> Settings {
        Settings {
            speed: 9,
            ..Settings::default()
        }
    }

    fn view(picture: &Arc<Picture>) -> Option<View> {
        Some(View {
            picture: picture.clone(),
            pointer: None,
        })
    }

    fn noise(dice: &mut StdRng) -> Arc<Picture> {
        use scrap::{EncodeYuvFormat, Pixfmt};
        let (w, h) = SIZE;
        let mut data = vec![128u8; w * h * 3 / 2];
        dice.fill(&mut data[..w * h]);
        let format = EncodeYuvFormat {
            pixfmt: Pixfmt::I420,
            w,
            h,
            stride: vec![w, w / 2, w / 2],
            u: w * h,
            v: w * h + w * h / 4,
        };
        Arc::new(Picture::copy_of(&format, &data).unwrap())
    }

    #[test]
    fn missing_settings_are_the_usual_ones() {
        let some: Settings = serde_json::from_str(r#"{"level":40,"something":"new"}"#).unwrap();
        assert_eq!(some.level, 40);
        assert_eq!(Settings { level: 46, ..some }, Settings::default());
        assert_eq!(Settings::default().within_limits(), Settings::default());
    }

    #[test]
    fn a_wrong_number_in_the_panel_does_no_harm() {
        let zero = r#"{"every_ms":0,"area":0,"level":99,"speed":-3,"threads":0,"share":0,
            "bits_a_second":0,"reserve_bits":0,"part_ms":0,"part_bytes":0,"key_ms":0,
            "key_pictures":0,"pause_ms":0}"#;
        let least = serde_json::from_str::<Settings>(zero).unwrap().within_limits();
        assert_eq!((least.every_ms, least.level, least.speed), (100, 63, 4));
        assert_eq!((least.threads, least.share, least.part_ms), (1, 5, 5_000));
        let most = Settings {
            every_ms: i64::MAX,
            area: usize::MAX,
            threads: u32::MAX,
            part_bytes: usize::MAX,
            ..Settings::default()
        };
        let most = most.within_limits();
        assert_eq!((most.every_ms, most.threads), (5_000, 4));
        assert_eq!((most.area, most.part_bytes), (MOST, 16_000_000));
        assert!(Recorder::new(most, (8_000, 8_000), 1, 0).is_err());
    }

    #[test]
    fn the_parts_join_without_a_gap() {
        let mut dice = StdRng::seed_from_u64(1);
        let mut recorder = Recorder::new(quick(), SIZE, 1, 0).unwrap();
        let mut parts = Vec::new();
        let mut at = 0;
        while at < 70_000 {
            // Something moves in some looks only.
            let new = (at / 250) % 3 == 0;
            let look = new.then(|| noise(&mut dice));
            parts.extend(recorder.look(at, look.as_ref().and_then(view)).unwrap());
            at += 250;
        }
        parts.push(recorder.finish(at, ""));
        assert_eq!(parts.len(), 5);
        let mut time = 0;
        for (index, part) in parts.iter().enumerate() {
            let (head, pictures) = read(part);
            assert_eq!(head["part"], index + 1);
            assert_eq!((&head["width"], &head["height"]), (&320.into(), &180.into()));
            assert_eq!(head["from_ms"], time);
            assert_eq!(head["end"], index == 4);
            assert_eq!(head["why"], "");
            assert!(!pictures.is_empty());
            for (place, picture) in pictures.iter().enumerate() {
                assert_eq!(picture.key, index == 0 && place == 0);
                assert_eq!(picture.at, time);
                assert!(picture.time > 0 && picture.bytes > 0);
                time += picture.time;
            }
            assert_eq!(head["until_ms"], time);
        }
        assert_eq!(time, 70_000);
    }

    #[test]
    fn a_screen_that_stands_still_costs_almost_nothing() {
        let still = noise(&mut StdRng::seed_from_u64(2));
        let mut recorder = Recorder::new(quick(), SIZE, 1, 0).unwrap();
        let mut parts = Vec::new();
        for look in 0..400 {
            // The same picture comes in a new copy too.
            let copy = Arc::new(Picture::clone(&still));
            let picture = if look % 4 == 0 { &copy } else { &still };
            parts.extend(recorder.look(look * 250, view(picture)).unwrap());
        }
        assert_eq!(parts.len(), 6);
        for (index, part) in parts.iter().enumerate() {
            let (_, pictures) = read(part);
            assert_eq!(pictures.len(), 1);
            assert_eq!(pictures[0].time, 15_000);
            assert!(index == 0 || pictures[0].bytes < 2_000, "{}", pictures[0].bytes);
        }
    }

    #[test]
    fn a_film_that_goes_on_begins_where_it_ended() {
        let picture = noise(&mut StdRng::seed_from_u64(3));
        let mut recorder = Recorder::new(quick(), SIZE, 8, 95_000).unwrap();
        // Too early, for example because the clock of the panel is a little different.
        assert!(recorder.look(94_000, view(&picture)).unwrap().is_none());
        let part = recorder.look(180_000, None).unwrap().unwrap();
        let (head, pictures) = read(&part);
        assert_eq!((&head["part"], &head["from_ms"]), (&8.into(), &95_000.into()));
        assert_eq!(head["until_ms"], 180_000);
        assert!(pictures[0].key);
        assert_eq!((pictures[0].at, pictures[0].time), (95_000, 85_000));
        let (head, pictures) = read(&recorder.finish(170_000, "no more room"));
        assert_eq!((&head["part"], &head["end"]), (&9.into(), &true.into()));
        assert_eq!(head["why"], "no more room");
        // Also a picture that came at the last moment has a length.
        assert_eq!((pictures[0].at, pictures[0].time), (180_000, 1));
    }

    #[test]
    fn a_visit_without_a_picture_has_an_end_too() {
        let (head, pictures) = read(&only_the_end(SIZE, 1, 0, ""));
        assert_eq!((&head["part"], &head["end"]), (&1.into(), &true.into()));
        assert_eq!(head["until_ms"], 0);
        assert!(pictures.is_empty());
    }

    #[test]
    fn the_pointer_is_in_the_film() {
        let still = noise(&mut StdRng::seed_from_u64(4));
        let shape = Arc::new(Pointer::arrow());
        let mut recorder = Recorder::new(quick(), SIZE, 1, 0).unwrap();
        for look in 0..8 {
            let pointer = PointerAt {
                shape: shape.clone(),
                x: if look < 4 { 20.0 } else { 90.0 },
                y: 40.0,
                size: 1.0,
            };
            let view = View {
                picture: still.clone(),
                pointer: Some(pointer),
            };
            assert!(recorder.look(look * 250, Some(view)).unwrap().is_none());
        }
        let (_, pictures) = read(&recorder.finish(2_000, ""));
        let times: Vec<_> = pictures.iter().map(|p| (p.at, p.time)).collect();
        assert_eq!(times, [(0, 1_000), (1_000, 1_000)]);
    }

    #[test]
    fn a_player_can_begin_every_minute() {
        let mut dice = StdRng::seed_from_u64(5);
        let mut recorder = Recorder::new(quick(), SIZE, 1, 0).unwrap();
        let mut parts = Vec::new();
        for look in 0..700 {
            parts.extend(recorder.look(look * 250, view(&noise(&mut dice))).unwrap());
        }
        let pictures = parts.iter().flat_map(|part| read(part).1);
        let keys: Vec<_> = pictures.filter(|p| p.key).map(|p| p.at / 1_000).collect();
        assert_eq!(keys.len(), 3, "{keys:?}");
        assert!((60..=66).contains(&keys[1]) && (120..=132).contains(&keys[2]), "{keys:?}");
    }

    #[test]
    fn a_video_does_not_make_the_film_big() {
        let mut dice = StdRng::seed_from_u64(6);
        let settings = Settings {
            bits_a_second: 100_000,
            reserve_bits: 500_000,
            level: 20,
            ..quick()
        };
        let mut recorder = Recorder::new(settings, SIZE, 1, 0).unwrap();
        let mut parts = Vec::new();
        for look in 0..480 {
            parts.extend(recorder.look(look * 250, view(&noise(&mut dice))).unwrap());
        }
        let pictures: Vec<_> = parts.iter().flat_map(|part| read(part).1).collect();
        let bytes: usize = pictures.iter().map(|p| p.bytes).sum();
        // Two minutes. Without a limit it would be many times that.
        assert!(bytes < 2_500_000, "{bytes}");
        assert!(pictures.iter().all(|p| p.time <= LONGEST_WAIT + 250));
    }

    #[test]
    fn the_budget_fills_up_again() {
        let settings = Settings {
            bits_a_second: 80_000,
            reserve_bits: 1_000_000,
            ..Settings::default()
        };
        let mut budget = Budget::new(&settings, 0);
        assert!(budget.allows(0));
        budget.spend(0, 135_000);
        assert!(!budget.allows(1_000) && budget.allows(1_020));
        budget.spend(1_020, usize::MAX);
        // It does not count more debt than it can save.
        assert_eq!(budget.left, -1_000_000);
        assert!(!budget.allows(6_019) && budget.allows(6_020));
        assert!(budget.allows(14_000));
    }

    #[test]
    fn short_rests_of_the_mouse_are_no_breaks() {
        let mut part = Part::new(SIZE, 1, 0);
        for at in [100, 100, 300, 5_200, 10_200, 10_100, 15_300, 30_000] {
            part.used(at, 5_000);
        }
        assert_eq!(part.active, [(100, 5_200), (10_200, 10_200), (15_300, 15_300), (30_000, 30_000)]);
        let head = read(&part.close(30_500, None)).0;
        assert_eq!(head["active"][0], serde_json::json!([100, 5_200]));
        // The next part goes on where the last one stopped.
        part.used(33_000, 5_000);
        part.used(40_000, 5_000);
        assert_eq!(part.active, [(30_000, 33_000), (40_000, 40_000)]);
        assert_eq!(read(&part.close(45_000, None)).0["active"][1][0], 40_000);
        assert_eq!(read(&part.close(60_000, None)).0["active"], serde_json::json!([]));
    }
}
