//! The film of a recorded visit: pictures of one size, packed small for the browser (VP9).
//!
//! The screen comes the way the app has it ready for the person who is connected. Here it is
//! brought to the size of the film, the mouse pointer is drawn on top, and the encoder keeps
//! only what has changed. A screen mostly stands still, so an hour takes little space.
//!
//! The app stops at once when something panics, and the visit with it. So nothing here may.

use super::vpx::{vp8e_enc_control_id::*, *};
use crate::{
    generate_call_macro, generate_call_ptr_macro, EncodeYuvFormat, Error, FilterMode, I420Copy,
    I420Scale, I444ToI420, NV12ToI420, Pixfmt, Result,
};
use hbb_common::log;
use std::{convert::TryFrom, os::raw::c_int, ptr, slice};

generate_call_macro!(call_vpx, false);
generate_call_macro!(call_yuv, false);
generate_call_ptr_macro!(call_vpx_ptr);

// The encoder takes 65535 at most, and no screen is that big.
const MAX_SIDE: usize = 16_384;
/// A smaller screen gets a border, so that a bigger one that comes later is not squeezed.
const SMALLEST: (usize, usize) = (1280, 720);
// The colors of black.
const BLACK: u8 = 16;
const GREY: u8 = 128;
// A pointer is drawn at least this high, in points of the film.
const POINTER_HEIGHT: f64 = 16.0;
const MAX_POINTER: usize = 512;

fn half(n: usize) -> usize {
    (n + 1) / 2
}

fn even(n: f64) -> usize {
    (n as usize / 2 * 2).max(2)
}

fn not_right(what: &str) -> Error {
    Error::FailedCall(what.to_owned())
}

/// A picture in the colors of the film (I420): the light of every point, and after that the
/// two colors of every block of four points. There are no gaps between the lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    width: usize,
    height: usize,
    data: Vec<u8>,
}

impl Picture {
    pub fn black(width: usize, height: usize) -> Self {
        let (width, height) = (width.clamp(2, MAX_SIDE), height.clamp(2, MAX_SIDE));
        let light = width * height;
        let mut data = vec![BLACK; light + 2 * half(width) * half(height)];
        data[light..].fill(GREY);
        Self {
            width,
            height,
            data,
        }
    }

    /// Copies the picture that the app has ready for its own encoder. Nothing when the format
    /// is another one or does not fit the data.
    pub fn copy_of(format: &EncodeYuvFormat, data: &[u8]) -> Option<Self> {
        let (width, height) = (format.w, format.h);
        let sides = 2..=MAX_SIDE;
        if !sides.contains(&width) || !sides.contains(&height) {
            return None;
        }
        let stride = |plane: usize| format.stride.get(plane).copied().unwrap_or(0);
        // The lines may be longer than the picture, but nothing is read behind the end.
        let plane = |start: usize, stride: usize, width: usize, height: usize| {
            let end = stride
                .checked_mul(height - 1)?
                .checked_add(width)?
                .checked_add(start)?;
            (stride >= width && end <= data.len()).then(|| data[start..].as_ptr())
        };
        let (w, h) = (half(width), half(height));
        let light = plane(0, stride(0), width, height)?;
        let mut copy = Self::black(width, height);
        let [y, u, v] = copy.planes();
        let failed = match format.pixfmt {
            Pixfmt::I420 => {
                let from_u = plane(format.u, stride(1), w, h)?;
                let from_v = plane(format.v, stride(2), w, h)?;
                unsafe {
                    I420Copy(
                        light,
                        stride(0) as _,
                        from_u,
                        stride(1) as _,
                        from_v,
                        stride(2) as _,
                        y,
                        width as _,
                        u,
                        w as _,
                        v,
                        w as _,
                        width as _,
                        height as _,
                    )
                }
            }
            Pixfmt::NV12 => {
                let both = plane(format.u, stride(1), 2 * w, h)?;
                unsafe {
                    NV12ToI420(
                        light,
                        stride(0) as _,
                        both,
                        stride(1) as _,
                        y,
                        width as _,
                        u,
                        w as _,
                        v,
                        w as _,
                        width as _,
                        height as _,
                    )
                }
            }
            Pixfmt::I444 => {
                let from_u = plane(format.u, stride(1), width, height)?;
                let from_v = plane(format.v, stride(2), width, height)?;
                unsafe {
                    I444ToI420(
                        light,
                        stride(0) as _,
                        from_u,
                        stride(1) as _,
                        from_v,
                        stride(2) as _,
                        y,
                        width as _,
                        u,
                        w as _,
                        v,
                        w as _,
                        width as _,
                        height as _,
                    )
                }
            }
            _ => return None,
        };
        (failed == 0).then_some(copy)
    }

    pub fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    fn colors_at(&self) -> [usize; 3] {
        let light = self.width * self.height;
        [0, light, light + half(self.width) * half(self.height)]
    }

    fn planes(&mut self) -> [*mut u8; 3] {
        let starts = self.colors_at();
        starts.map(|start| self.data[start..].as_mut_ptr())
    }

    /// Draws the pointer with its tip at `x`, `y`. `scale` is points of the film for every
    /// point of the pointer.
    fn draw(&mut self, pointer: &Pointer, x: f64, y: f64, scale: f64) {
        let (width, height) = (self.width as i64, self.height as i64);
        let (left, top) = (x - pointer.tip.0 * scale, y - pointer.tip.1 * scale);
        let (right, bottom) = (
            left + pointer.width as f64 * scale,
            top + pointer.height as f64 * scale,
        );
        // A color belongs to four points, so it begins at an even one.
        let first = |start: f64| (start.floor() as i64).max(0) / 2 * 2;
        let last = |end: f64, side: i64| (end.ceil() as i64).min(side);
        let [_, u, v] = self.colors_at();
        for row in (first(top)..last(bottom, height)).step_by(2) {
            for column in (first(left)..last(right, width)).step_by(2) {
                let mut four = Color::default();
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (px, py) = (column + dx, row + dy);
                    if px >= width || py >= height {
                        continue;
                    }
                    let color = pointer.color(
                        (px as f64 - left) / scale,
                        (py as f64 - top) / scale,
                        1.0 / scale,
                    );
                    self.cover((py * width + px) as usize, color.light(), color.cover);
                    four = four.plus(&color);
                }
                let color = four.part_of(4);
                let at = ((row / 2) * half(self.width) as i64 + column / 2) as usize;
                self.cover(u + at, color.blue(), color.cover);
                self.cover(v + at, color.red(), color.cover);
            }
        }
    }

    fn cover(&mut self, at: usize, value: i32, cover: i32) {
        if let Some(point) = self.data.get_mut(at) {
            let below = i32::from(*point) * (255 - cover) / 255;
            *point = (value + below).clamp(0, 255) as u8;
        }
    }
}

/// Red, green, blue and how much of the picture below is covered. The colors are already
/// multiplied with the cover, as all systems deliver them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Color {
    r: i32,
    g: i32,
    b: i32,
    cover: i32,
}

impl Color {
    fn plus(&self, other: &Self) -> Self {
        Self {
            r: self.r + other.r,
            g: self.g + other.g,
            b: self.b + other.b,
            cover: self.cover + other.cover,
        }
    }

    fn part_of(&self, parts: i32) -> Self {
        let part = |sum: i32| (sum + parts / 2) / parts;
        Self {
            r: part(self.r),
            g: part(self.g),
            b: part(self.b),
            cover: part(self.cover),
        }
    }

    // The same colors as the picture has: BT.601, 16 to 235.
    fn light(&self) -> i32 {
        (66 * self.r + 129 * self.g + 25 * self.b + 128) / 256 + 16 * self.cover / 255
    }

    fn blue(&self) -> i32 {
        (112 * self.b - 38 * self.r - 74 * self.g) / 256 + 128 * self.cover / 255
    }

    fn red(&self) -> i32 {
        (112 * self.r - 94 * self.g - 18 * self.b) / 256 + 128 * self.cover / 255
    }
}

/// The mouse pointer. The systems do not put it in the picture of the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Pointer {
    width: usize,
    height: usize,
    tip: (f64, f64),
    /// Red, green, blue and cover of every point.
    colors: Vec<u8>,
}

impl Pointer {
    pub fn new(width: i32, height: i32, tip: (i32, i32), colors: Vec<u8>) -> Option<Self> {
        let sides = 1..=MAX_POINTER;
        let (width, height) = (usize::try_from(width).ok()?, usize::try_from(height).ok()?);
        if !sides.contains(&width) || !sides.contains(&height) {
            return None;
        }
        // One that covers nothing would look like a mistake.
        let is_seen = colors.chunks_exact(4).any(|color| color[3] > 0);
        (is_seen && colors.len() == width * height * 4).then(|| Self {
            width,
            height,
            tip: (f64::from(tip.0), f64::from(tip.1)),
            colors,
        })
    }

    /// A plain arrow, for the time when the system does not tell how its own one looks.
    pub fn arrow() -> Self {
        const LINES: [&str; 19] = [
            "#           ",
            "##          ",
            "#.#         ",
            "#..#        ",
            "#...#       ",
            "#....#      ",
            "#.....#     ",
            "#......#    ",
            "#.......#   ",
            "#........#  ",
            "#.........# ",
            "#......#####",
            "#...#..#    ",
            "#..##..#    ",
            "#.#  #..#   ",
            "##   #..#   ",
            "#     #..#  ",
            "      #..#  ",
            "       ##   ",
        ];
        let colors = LINES
            .iter()
            .flat_map(|line| line.bytes())
            .flat_map(|sign| match sign {
                b'#' => [0, 0, 0, 255],
                b'.' => [255; 4],
                _ => [0; 4],
            })
            .collect();
        Self {
            width: LINES[0].len(),
            height: LINES.len(),
            tip: (0.0, 0.0),
            colors,
        }
    }

    /// The color of a square with the side `side` that begins at `x`, `y`.
    fn color(&self, x: f64, y: f64, side: f64) -> Color {
        let mut sum = Color::default();
        for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
            sum = sum.plus(&self.point(x + dx * side, y + dy * side));
        }
        sum.part_of(4)
    }

    fn point(&self, x: f64, y: f64) -> Color {
        if !(x >= 0.0 && y >= 0.0 && x < self.width as f64 && y < self.height as f64) {
            return Color::default();
        }
        let at = (y as usize * self.width + x as usize) * 4;
        match self.colors.get(at..at + 4) {
            Some(color) => Color {
                r: i32::from(color[0]),
                g: i32::from(color[1]),
                b: i32::from(color[2]),
                cover: i32::from(color[3]),
            },
            None => Color::default(),
        }
    }
}

/// The size of a film. The first screen decides, because a film keeps its size to the end.
/// `area` is how many points a picture may have.
pub fn film_size(screen: (usize, usize), area: usize) -> (usize, usize) {
    let (mut width, mut height) = (screen.0.clamp(2, MAX_SIDE), screen.1.clamp(2, MAX_SIDE));
    let smallest = SMALLEST.0 * SMALLEST.1;
    if width * height < smallest {
        width = width.max(SMALLEST.0);
        height = height.max(SMALLEST.1);
    }
    let smaller = (area.max(smallest) as f64 / (width * height) as f64).sqrt();
    let smaller = smaller.min(1.0);
    (even(width as f64 * smaller), even(height as f64 * smaller))
}

/// Where a screen goes in the film: in the middle, and smaller when it does not fit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Place {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}

impl Place {
    fn of(screen: (usize, usize), film: (usize, usize)) -> Self {
        let fits = |film: usize, screen: usize| film as f64 / screen.max(1) as f64;
        let scale = fits(film.0, screen.0).min(fits(film.1, screen.1)).min(1.0);
        // The small addition is for sides that fit exactly.
        let width = even(screen.0 as f64 * scale + 0.001).min(film.0);
        let height = even(screen.1 as f64 * scale + 0.001).min(film.1);
        Self {
            x: (film.0 - width) / 4 * 2,
            y: (film.1 - height) / 4 * 2,
            width,
            height,
        }
    }
}

/// What the film shows next: the screen in its place, and the mouse pointer on top.
pub struct Canvas {
    /// Without the pointer, so that the pointer can move while the screen stands still.
    screen: Picture,
    shown: Picture,
    from: (usize, usize),
    place: Place,
}

impl Canvas {
    pub fn new(size: (usize, usize)) -> Self {
        let screen = Picture::black(even(size.0 as f64), even(size.1 as f64));
        Self {
            shown: screen.clone(),
            screen,
            from: (0, 0),
            place: Place::default(),
        }
    }

    pub fn size(&self) -> (usize, usize) {
        self.screen.size()
    }

    /// Puts a new picture of the screen in its place.
    pub fn show(&mut self, picture: &Picture) -> Result<()> {
        if self.from != picture.size() {
            let film = self.screen.size();
            // Another screen: nothing of the last one may stay at the border.
            self.screen = Picture::black(film.0, film.1);
            self.place = Place::of(picture.size(), film);
            self.from = picture.size();
        }
        let (width, height) = picture.size();
        let place = self.place;
        let [from_y, from_u, from_v] = picture
            .colors_at()
            .map(|start| picture.data[start..].as_ptr());
        let film = self.screen.width;
        let [y, u, v] = self.screen.planes();
        // Both corners are even, and the place lies inside of the film.
        let light = place.y * film + place.x;
        let color = place.y / 2 * half(film) + place.x / 2;
        let (y, u, v) = unsafe { (y.add(light), u.add(color), v.add(color)) };
        // A screen with an uneven side loses its last line. That is better than to blur it.
        if place.width + 1 >= width && place.height + 1 >= height {
            call_yuv!(I420Copy(
                from_y,
                width as _,
                from_u,
                half(width) as _,
                from_v,
                half(width) as _,
                y,
                film as _,
                u,
                half(film) as _,
                v,
                half(film) as _,
                place.width as _,
                place.height as _,
            ));
        } else {
            call_yuv!(I420Scale(
                from_y,
                width as _,
                from_u,
                half(width) as _,
                from_v,
                half(width) as _,
                width as _,
                height as _,
                y,
                film as _,
                u,
                half(film) as _,
                v,
                half(film) as _,
                place.width as _,
                place.height as _,
                FilterMode::kFilterBox,
            ));
        }
        Ok(())
    }

    /// The finished picture. The position of the pointer counts in points of the screen, and
    /// `size` is points of the screen for every point of the pointer.
    pub fn with(&mut self, pointer: Option<(&Pointer, f64, f64, f64)>) -> &Picture {
        self.shown.data.copy_from_slice(&self.screen.data);
        if let Some((pointer, x, y, size)) = pointer {
            let scale = self.place.width as f64 / self.from.0.max(1) as f64;
            // It must not get lost in the small picture of a big screen.
            let least = (POINTER_HEIGHT / pointer.height as f64).min(1.0);
            let of_pointer = (scale * size).max(least);
            let x = self.place.x as f64 + x * scale;
            let y = self.place.y as f64 + y * scale;
            if x.is_finite() && y.is_finite() && of_pointer.is_finite() {
                self.shown.draw(pointer, x, y, of_pointer);
            }
        }
        &self.shown
    }
}

/// How the film is packed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Packing {
    /// 0 is the best picture, 63 the smallest film.
    pub level: u32,
    /// 5 takes its time and saves space, 9 is the quickest.
    pub speed: i32,
    pub threads: u32,
}

/// One packed picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Packet {
    /// It does not need the pictures before it. A player can begin here.
    pub key: bool,
    pub data: Vec<u8>,
}

/// Packs the pictures of one film.
pub struct Film {
    encoder: vpx_codec_ctx_t,
    size: (usize, usize),
    last: Option<i64>,
}

impl Film {
    pub fn new(size: (usize, usize), packing: Packing) -> Result<Self> {
        let sides = 2..=MAX_SIDE;
        if !sides.contains(&size.0) || !sides.contains(&size.1) || size.0 % 2 + size.1 % 2 > 0 {
            return Err(not_right("a film cannot have this size"));
        }
        let vp9 = call_vpx_ptr!(vpx_codec_vp9_cx());
        let mut config = unsafe { std::mem::MaybeUninit::zeroed().assume_init() };
        call_vpx!(vpx_codec_enc_config_default(vp9, &mut config, 0));
        config.g_w = size.0 as _;
        config.g_h = size.1 as _;
        config.g_timebase.num = 1;
        config.g_timebase.den = 1000;
        config.g_threads = packing.threads as _;
        config.g_profile = 0;
        config.g_error_resilient = 0;
        config.g_lag_in_frames = 0;
        // Always the same sharpness. What changes is the space that a picture takes.
        config.rc_end_usage = vpx_rc_mode::VPX_Q;
        config.rc_min_quantizer = 0;
        config.rc_max_quantizer = 63;
        config.rc_dropframe_thresh = 0;
        // Whoever adds the pictures also says when the player needs a place to begin.
        // Without the second line the encoder makes a whole picture of itself after every 128.
        config.kf_mode = vpx_kf_mode::VPX_KF_DISABLED;
        config.kf_max_dist = 1_000_000;

        let mut encoder = Default::default();
        call_vpx!(vpx_codec_enc_init_ver(
            &mut encoder,
            vp9,
            &config,
            0,
            VPX_ENCODER_ABI_VERSION as _
        ));
        // From here on the encoder is given back also when something does not work.
        let mut film = Self {
            encoder,
            size,
            last: None,
        };
        for (setting, value) in [
            (VP8E_SET_CPUUSED, packing.speed as c_int),
            (VP8E_SET_CQ_LEVEL, packing.level.min(63) as c_int),
            // Windows and text instead of a camera. Without it an hour takes five times the space.
            (
                VP9E_SET_TUNE_CONTENT,
                vp9e_tune_content::VP9E_CONTENT_SCREEN as c_int,
            ),
            (VP9E_SET_TILE_COLUMNS, 0),
            (VP9E_SET_FRAME_PARALLEL_DECODING, 0),
            (
                VP9E_SET_COLOR_SPACE,
                vpx_color_space::VPX_CS_BT_601 as c_int,
            ),
            (
                VP9E_SET_COLOR_RANGE,
                vpx_color_range::VPX_CR_STUDIO_RANGE as c_int,
            ),
        ] {
            call_vpx!(vpx_codec_control_(
                &mut film.encoder,
                setting as _,
                value as c_int
            ));
        }
        Ok(film)
    }

    /// Packs the next picture. `at` is its time in milliseconds.
    pub fn add(&mut self, picture: &Picture, at: i64, key: bool) -> Result<Packet> {
        if picture.size() != self.size {
            return Err(not_right("the picture does not have the size of the film"));
        }
        // The encoder does not take the same time twice.
        let at = self.last.map_or(at, |last| at.max(last.saturating_add(1)));
        let mut image = Default::default();
        call_vpx_ptr!(vpx_img_wrap(
            &mut image,
            vpx_img_fmt::VPX_IMG_FMT_I420,
            self.size.0 as _,
            self.size.1 as _,
            1,
            picture.data.as_ptr() as _,
        ));
        let flags = if key { VPX_EFLAG_FORCE_KF } else { 0 };
        call_vpx!(vpx_codec_encode(
            &mut self.encoder,
            &image,
            at as _,
            1,
            flags as _,
            VPX_DL_REALTIME as _,
        ));
        self.last = Some(at);
        self.packet()
            .ok_or_else(|| not_right("the encoder did not give the picture back"))
    }

    fn packet(&mut self) -> Option<Packet> {
        let mut found: Option<Packet> = None;
        let mut iter = ptr::null();
        loop {
            let packet = unsafe { vpx_codec_get_cx_data(&mut self.encoder, &mut iter).as_ref() };
            let Some(packet) = packet else {
                return found;
            };
            if packet.kind != vpx_codec_cx_pkt_kind::VPX_CODEC_CX_FRAME_PKT {
                continue;
            }
            let frame = unsafe { &packet.data.frame };
            if frame.buf.is_null() || frame.sz == 0 {
                continue;
            }
            let data = unsafe { slice::from_raw_parts(frame.buf as *const u8, frame.sz as usize) };
            match &mut found {
                Some(found) => found.data.extend_from_slice(data),
                None => {
                    found = Some(Packet {
                        key: frame.flags & VPX_FRAME_IS_KEY != 0,
                        data: data.to_vec(),
                    })
                }
            }
        }
    }
}

impl Drop for Film {
    fn drop(&mut self) {
        unsafe { vpx_codec_destroy(&mut self.encoder) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GoogleImage, VpxDecoder, VpxDecoderConfig, VpxVideoCodecId};

    const PACKING: Packing = Packing {
        level: 40,
        speed: 5,
        threads: 1,
    };

    /// Windows with lines of text, as an office screen has them.
    fn screen(width: usize, height: usize, line: usize) -> Picture {
        let mut picture = Picture::black(width, height);
        for y in 0..height {
            for x in 0..width {
                let text = y / 12 <= line && y % 12 < 8 && (x * 7 + y / 12 * 13) % 11 < 4;
                picture.data[y * width + x] = if text { 40 } else { 220 };
            }
        }
        picture
    }

    fn unpack(decoder: &mut VpxDecoder, packet: &Packet) -> Picture {
        let images: Vec<_> = decoder.decode(&packet.data).unwrap().collect();
        assert_eq!(images.len(), 1);
        let image = &images[0];
        let mut picture = Picture::black(image.width(), image.height());
        let (planes, strides) = (image.planes(), image.stride());
        let (width, height) = picture.size();
        for (plane, start) in picture.colors_at().iter().enumerate() {
            let (width, height) = match plane {
                0 => (width, height),
                _ => (half(width), half(height)),
            };
            for line in 0..height {
                let from = unsafe {
                    slice::from_raw_parts(planes[plane].add(line * strides[plane] as usize), width)
                };
                let to = start + line * width;
                picture.data[to..to + width].copy_from_slice(from);
            }
        }
        // The decoder keeps the memory of its picture.
        std::mem::forget(images);
        picture
    }

    fn differs(a: &Picture, b: &Picture) -> f64 {
        assert_eq!(a.size(), b.size());
        let sum: u64 = a
            .data
            .iter()
            .zip(&b.data)
            .map(|(a, b)| u64::from(a.abs_diff(*b)))
            .sum();
        sum as f64 / a.data.len() as f64
    }

    #[test]
    fn a_film_can_be_played_again() {
        let mut film = Film::new((640, 480), PACKING).unwrap();
        let mut decoder = VpxDecoder::new(VpxDecoderConfig {
            codec: VpxVideoCodecId::VP9,
        })
        .unwrap();
        for number in 0..12 {
            let picture = screen(640, 480, number * 3);
            let packet = film
                .add(&picture, number as i64 * 250, number % 6 == 0)
                .unwrap();
            assert_eq!(packet.key, number % 6 == 0, "picture {number}");
            let played = unpack(&mut decoder, &packet);
            assert!(differs(&picture, &played) < 6.0, "picture {number}");
        }
    }

    #[test]
    fn a_player_can_begin_at_every_key_picture() {
        let mut film = Film::new((320, 240), PACKING).unwrap();
        film.add(&screen(320, 240, 2), 0, true).unwrap();
        film.add(&screen(320, 240, 4), 250, false).unwrap();
        let picture = screen(320, 240, 9);
        let key = film.add(&picture, 500, true).unwrap();
        let next = film.add(&screen(320, 240, 10), 750, false).unwrap();
        let mut decoder = VpxDecoder::new(VpxDecoderConfig {
            codec: VpxVideoCodecId::VP9,
        })
        .unwrap();
        assert!(differs(&picture, &unpack(&mut decoder, &key)) < 6.0);
        assert!(differs(&screen(320, 240, 10), &unpack(&mut decoder, &next)) < 6.0);
    }

    #[test]
    fn whole_pictures_come_only_when_asked_for() {
        let mut film = Film::new((160, 120), PACKING).unwrap();
        for number in 0..300 {
            let packet = film
                .add(&screen(160, 120, number), number as i64 * 250, number == 0)
                .unwrap();
            assert_eq!(packet.key, number == 0, "picture {number}");
        }
    }

    #[test]
    fn a_screen_that_stands_still_takes_no_space() {
        let mut film = Film::new((1280, 720), PACKING).unwrap();
        let picture = screen(1280, 720, 40);
        let first = film.add(&picture, 0, true).unwrap();
        // The first ones may still sharpen the picture.
        for number in 1..5 {
            film.add(&picture, number * 30_000, false).unwrap();
        }
        let same = film.add(&picture, 150_000, false).unwrap();
        assert!(first.data.len() > 5_000, "{}", first.data.len());
        assert!(same.data.len() < 200, "{}", same.data.len());
    }

    #[test]
    fn the_same_time_twice_does_not_stop_the_film() {
        let mut film = Film::new((320, 240), PACKING).unwrap();
        for at in [0, 0, 5, 3, 250] {
            film.add(&screen(320, 240, 5), at, at == 0).unwrap();
        }
    }

    #[test]
    fn a_picture_of_another_size_is_refused() {
        let mut film = Film::new((320, 240), PACKING).unwrap();
        assert!(film.add(&Picture::black(640, 480), 0, true).is_err());
        assert!(film.add(&Picture::black(320, 240), 0, true).is_ok());
        for size in [(0, 0), (321, 240), (320, 241), (320, 100_000)] {
            assert!(Film::new(size, PACKING).is_err());
        }
    }

    #[test]
    fn the_first_screen_decides_the_size_of_the_film() {
        const AREA: usize = 1920 * 1080;
        assert_eq!(film_size((1920, 1080), AREA), (1920, 1080));
        assert_eq!(film_size((1080, 1920), AREA), (1080, 1920));
        assert_eq!(film_size((2560, 1440), AREA), (1920, 1080));
        assert_eq!(film_size((3840, 2160), AREA), (1920, 1080));
        assert_eq!(film_size((1366, 768), AREA), (1366, 768));
        assert_eq!(film_size((1367, 769), AREA), (1366, 768));
        assert_eq!(film_size((800, 600), AREA), (1280, 720));
        assert_eq!(film_size((1024, 768), AREA), (1280, 768));
        assert_eq!(film_size((600, 1024), AREA), (1280, 1024));
        for screen in [(0, 0), (1, 1), (3440, 1440), (99_999, 1), (5, 99_999)] {
            let (width, height) = film_size(screen, AREA);
            assert!(width % 2 == 0 && height % 2 == 0);
            assert!(width >= 2 && height >= 2 && width * height <= AREA);
        }
        // A limit that makes no sense does not make a film that nobody can read.
        assert_eq!(film_size((1920, 1080), 0), (1280, 720));
    }

    #[test]
    fn a_screen_is_in_the_middle_and_never_gets_bigger() {
        let place = |screen, film| {
            let place = Place::of(screen, film);
            (place.x, place.y, place.width, place.height)
        };
        let film = (1920, 1080);
        assert_eq!(place((1920, 1080), film), (0, 0, 1920, 1080));
        assert_eq!(place((1280, 720), film), (320, 180, 1280, 720));
        assert_eq!(place((2560, 1440), film), (0, 0, 1920, 1080));
        assert_eq!(place((1080, 1920), film), (656, 0, 606, 1080));
        assert_eq!(place((1367, 769), (1366, 768)), (0, 0, 1364, 768));
        for screen in [(1, 1), (3, 9999), (9999, 3), (1023, 767), (0, 0)] {
            let (x, y, width, height) = place(screen, film);
            assert!(x % 2 == 0 && y % 2 == 0 && width % 2 == 0 && height % 2 == 0);
            assert!(x + width <= 1920 && y + height <= 1080);
        }
    }

    #[test]
    fn nothing_of_the_last_screen_stays_at_the_border() {
        let mut canvas = Canvas::new((640, 480));
        canvas.show(&screen(640, 480, 100)).unwrap();
        assert_eq!(canvas.with(None).data, screen(640, 480, 100).data);
        canvas.show(&screen(320, 240, 100)).unwrap();
        let shown = canvas.with(None);
        assert_eq!(shown.data[0], BLACK);
        assert_eq!(shown.data[640 * 479 + 639], BLACK);
        assert_eq!(
            shown.data[120 * 640 + 160..120 * 640 + 480],
            screen(320, 240, 100).data[..320]
        );
    }

    #[test]
    fn a_big_screen_becomes_smaller() {
        let mut canvas = Canvas::new((640, 360));
        let mut big = Picture::black(1281, 721);
        big.data.fill(200);
        canvas.show(&big).unwrap();
        let shown = canvas.with(None);
        assert_eq!(shown.data[180 * 640 + 320], 200);
        assert_eq!(shown.data[640 * 360 + 90 * 320 + 160], 200);
    }

    #[test]
    fn all_formats_of_the_app_are_taken() {
        let (width, height) = (66, 34);
        let (w, h) = (half(width), half(height));
        // A line is longer than the picture, as the encoders want it.
        let stride = 128;
        let mut data = vec![0; stride * height * 3];
        for y in 0..height {
            for x in 0..width {
                data[y * stride + x] = (x + y) as u8;
            }
        }
        let check = |copy: Picture, name: &str| {
            assert_eq!(copy.size(), (width, height));
            assert_eq!(copy.data[3 * width + 5], 8, "{name}");
            let [_, u, v] = copy.colors_at();
            assert!(copy.data[u..v].iter().all(|b| *b == 90), "{name}");
            assert!(copy.data[v..].iter().all(|b| *b == 160), "{name}");
        };

        let mut i420 = data.clone();
        let (u, v) = (stride * height, stride * height + 64 * h);
        for y in 0..h {
            i420[u + y * 64..u + y * 64 + w].fill(90);
            i420[v + y * 64..v + y * 64 + w].fill(160);
        }
        let format = EncodeYuvFormat {
            pixfmt: Pixfmt::I420,
            w: width,
            h: height,
            stride: vec![stride, 64, 64],
            u,
            v,
        };
        check(Picture::copy_of(&format, &i420).unwrap(), "I420");
        // One byte less than the last line needs.
        let end = v + 64 * (h - 1) + w;
        assert!(Picture::copy_of(&format, &i420[..end]).is_some());
        assert!(Picture::copy_of(&format, &i420[..end - 1]).is_none());

        let mut nv12 = data.clone();
        for y in 0..h {
            for x in 0..w {
                nv12[u + y * stride + 2 * x] = 90;
                nv12[u + y * stride + 2 * x + 1] = 160;
            }
        }
        let format = EncodeYuvFormat {
            pixfmt: Pixfmt::NV12,
            stride: vec![stride, stride],
            v: 0,
            ..format
        };
        check(Picture::copy_of(&format, &nv12).unwrap(), "NV12");
        let end = u + stride * (h - 1) + 2 * w;
        assert!(Picture::copy_of(&format, &nv12[..end]).is_some());
        assert!(Picture::copy_of(&format, &nv12[..end - 1]).is_none());

        let mut i444 = data;
        i444[stride * height..stride * height * 2].fill(90);
        i444[stride * height * 2..].fill(160);
        let format = EncodeYuvFormat {
            pixfmt: Pixfmt::I444,
            stride: vec![stride; 3],
            u: stride * height,
            v: stride * height * 2,
            ..format
        };
        check(Picture::copy_of(&format, &i444).unwrap(), "I444");

        for (width, height, strides) in [
            (0, 0, vec![stride; 3]),
            (1, 1, vec![stride; 3]),
            (99_999, 2, vec![stride; 3]),
            (width, height, vec![]),
            (width, height, vec![usize::MAX; 3]),
            (width, height, vec![8; 3]),
        ] {
            let format = EncodeYuvFormat {
                pixfmt: Pixfmt::I444,
                w: width,
                h: height,
                stride: strides,
                u: usize::MAX,
                v: 7,
            };
            assert!(Picture::copy_of(&format, &i444).is_none());
        }
    }

    #[test]
    fn the_pointer_is_on_top_of_the_screen() {
        let mut canvas = Canvas::new((640, 480));
        let mut white = Picture::black(640, 480);
        white.data[..640 * 480].fill(235);
        canvas.show(&white).unwrap();
        let arrow = Pointer::arrow();
        let shown = canvas.with(Some((&arrow, 100.0, 50.0, 1.0)));
        let light = |x: usize, y: usize| shown.data[y * 640 + x];
        assert!(light(100, 50) < 20, "the tip is black");
        assert!(light(102, 57) > 230, "inside it is white");
        assert_eq!(light(99, 50), 235);
        assert_eq!(light(100, 49), 235);
        assert_eq!(light(111, 50), 235);
        // It is not drawn into the screen itself.
        assert_eq!(canvas.with(None).data, white.data);
    }

    #[test]
    fn a_pointer_at_the_border_does_no_harm() {
        let mut canvas = Canvas::new((640, 480));
        canvas.show(&screen(640, 480, 9)).unwrap();
        let arrow = Pointer::arrow();
        for (x, y) in [
            (0.0, 0.0),
            (639.0, 479.0),
            (-5.0, -9.0),
            (640.0, 480.0),
            (-1e9, 1e9),
            (1e300, 1e300),
            (f64::NAN, 1.0),
            (f64::INFINITY, 1.0),
        ] {
            for size in [0.0, 0.001, 1.0, 2.0, 500.0, f64::NAN] {
                canvas.with(Some((&arrow, x, y, size)));
            }
        }
    }

    #[test]
    fn a_pointer_stays_visible_on_a_big_screen() {
        let mut canvas = Canvas::new((1280, 720));
        let mut white = Picture::black(5120, 2880);
        white.data[..5120 * 2880].fill(235);
        canvas.show(&white).unwrap();
        let arrow = Pointer::arrow();
        let shown = canvas.with(Some((&arrow, 2560.0, 1440.0, 1.0)));
        let dark: Vec<usize> = (0..720)
            .filter(|y| shown.data[y * 1280 + 640] < 150)
            .collect();
        assert_eq!(dark.first(), Some(&360));
        assert!(dark.len() >= 12, "{dark:?}");
    }

    #[test]
    fn half_covered_points_mix_with_the_screen() {
        // White, half covered. The colors are already multiplied with the cover.
        let pointer = Pointer::new(16, 16, (0, 0), [128; 4].repeat(256)).unwrap();
        let mut canvas = Canvas::new((640, 480));
        canvas.show(&Picture::black(640, 480)).unwrap();
        let shown = canvas.with(Some((&pointer, 10.0, 10.0, 1.0)));
        let light = shown.data[15 * 640 + 15];
        assert!((120..=132).contains(&light), "{light}");
        let [_, u, v] = shown.colors_at();
        for start in [u, v] {
            let color = shown.data[start + 7 * 320 + 7];
            assert!((126..=130).contains(&color), "{color}");
        }
    }

    #[test]
    fn a_red_pointer_is_red() {
        let pointer = Pointer::new(16, 16, (0, 0), [255, 0, 0, 255].repeat(256)).unwrap();
        let mut canvas = Canvas::new((640, 480));
        canvas.show(&Picture::black(640, 480)).unwrap();
        let shown = canvas.with(Some((&pointer, 10.0, 10.0, 1.0)));
        let [_, u, v] = shown.colors_at();
        let at = 7 * 320 + 7;
        // Red in BT.601: 81, 90, 240.
        assert!(shown.data[15 * 640 + 15].abs_diff(81) < 3);
        assert!(shown.data[u + at].abs_diff(90) < 3);
        assert!(shown.data[v + at].abs_diff(240) < 3);
    }

    #[test]
    fn a_pointer_that_makes_no_sense_is_not_taken() {
        assert!(Pointer::new(2, 2, (0, 0), vec![9; 16]).is_some());
        assert!(Pointer::new(2, 2, (0, 0), vec![9; 15]).is_none());
        assert!(Pointer::new(2, 2, (0, 0), vec![0; 16]).is_none());
        assert!(Pointer::new(0, 0, (0, 0), vec![]).is_none());
        assert!(Pointer::new(-2, 2, (0, 0), vec![9; 16]).is_none());
        assert!(Pointer::new(9999, 1, (0, 0), vec![9; 9999 * 4]).is_none());
        // The tip may lie outside.
        assert!(Pointer::new(2, 2, (-50, 700), vec![9; 16]).is_some());
    }
}
