//! The see-through window on the screens of a computer that is being visited. It shows where the
//! mouse of a visitor is, and what the visitor draws (`soni_drawing`).
//!
//! It lies above everything and lets the mouse through. It never takes the keyboard, it is not
//! among the windows that a person can switch to, and it works only while something moves.

use super::{
    server::{Ripple, EVENT_PROXY},
    win_linux::{create_font_face, draw_text},
    Cursor, CustomEvent,
};
use crate::soni_drawing::Board;
use hbb_common::{anyhow::anyhow, log, ResultType};
use softbuffer::{Context, Surface};
use std::{
    collections::HashMap,
    num::NonZeroU32,
    sync::Arc,
    time::{Duration, Instant},
};
use tao::{
    dpi::{PhysicalPosition, PhysicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::windows::{WindowBuilderExtWindows, WindowExtWindows},
    window::WindowBuilder,
};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, PixmapMut, Stroke, Transform};
use windows::{
    core::w,
    Win32::{
        Foundation::{HANDLE, HWND, RECT},
        UI::WindowsAndMessaging::{
            GetWindowLongPtrW, GetWindowRect, SetPropW, SetWindowLongPtrW, SetWindowPos,
            GWL_EXSTYLE, GWL_STYLE, HWND_TOPMOST, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
            SWP_NOSIZE, SWP_NOZORDER, WS_CAPTION, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
            WS_EX_TOOLWINDOW, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
        },
    },
};

/// A picture this often is enough for a hand that draws.
const FRAME: Duration = Duration::from_millis(33);
/// While something is shown, the window looks this often whether the screens are still the same.
const LOOK: Duration = Duration::from_secs(2);
/// Windows may move or stretch the window; so often in a row it is put right again.
const TRIES: u8 = 5;

/// Where all screens of this computer lie together, in pixels: left, top, width, height.
type Area = (i32, i32, u32, u32);

fn screens() -> Option<Area> {
    super::server::get_displays_rect()
        .ok()
        .filter(|(_, _, width, height)| *width > 0 && *height > 0)
}

fn lies(window: HWND) -> Option<Area> {
    let mut at = RECT::default();
    unsafe { GetWindowRect(window, &mut at) }.ok()?;
    Some((
        at.left,
        at.top,
        (at.right - at.left) as u32,
        (at.bottom - at.top) as u32,
    ))
}

/// Lays the window over all screens and above every other one, without giving it the keyboard.
fn place(window: HWND, (left, top, width, height): Area) {
    if let Err(e) = unsafe {
        SetWindowPos(
            window,
            Some(HWND_TOPMOST),
            left,
            top,
            width as i32,
            height as i32,
            SWP_NOACTIVATE,
        )
    } {
        log::error!("Failed to place the whiteboard: {}", e);
    }
}

/// Nobody can switch to this window, it has no frame and no button to close it (Windows draws
/// them even on a see-through window), and Windows does not take it for a program that fills the
/// screen (it would hide the taskbar and hold back messages).
fn hold_back(window: HWND) {
    let frame = WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;
    let quiet = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_STYLE) as u32;
        let bare = style & !frame.0 | WS_POPUP.0;
        SetWindowLongPtrW(window, GWL_STYLE, bare as isize);
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
        let aside = style & !WS_EX_APPWINDOW.0 | quiet.0;
        SetWindowLongPtrW(window, GWL_EXSTYLE, aside as isize);
        let same = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
        if let Err(e) = SetWindowPos(window, None, 0, 0, 0, 0, same | SWP_FRAMECHANGED) {
            log::error!("Failed to take the frame off the whiteboard: {}", e);
        }
        if let Err(e) = SetPropW(window, w!("NonRudeHWND"), Some(HANDLE(1 as _))) {
            log::error!("Failed to mark the whiteboard: {}", e);
        }
    }
}

pub(super) fn create_event_loop() -> ResultType<()> {
    let face = match create_font_face() {
        Ok(face) => Some(face),
        Err(err) => {
            log::error!("Failed to create font face: {}", err);
            None
        }
    };

    let event_loop = EventLoopBuilder::<(String, CustomEvent)>::with_user_event().build();
    let mut window_builder = WindowBuilder::new()
        .with_title("Soni Desktop whiteboard")
        .with_transparent(true)
        .with_always_on_top(true)
        .with_skip_taskbar(true)
        .with_focused(false)
        .with_decorations(false)
        // The shadow would leave a line of a title bar at the top of the screen.
        .with_undecorated_shadow(false);

    let mut area = screens();
    if let Some((left, top, ..)) = area {
        window_builder = window_builder
            .with_position(PhysicalPosition::new(left, top))
            .with_inner_size(PhysicalSize::new(1, 1));
    } else {
        window_builder =
            window_builder.with_fullscreen(Some(tao::window::Fullscreen::Borderless(None)));
    }

    let window = Arc::new(window_builder.build::<(String, CustomEvent)>(&event_loop)?);
    window.set_ignore_cursor_events(true)?;
    let handle = HWND(window.hwnd() as _);
    hold_back(handle);

    let context = Context::new(window.clone()).map_err(|e| {
        log::error!("Failed to create context: {}", e);
        anyhow!(e.to_string())
    })?;
    let mut surface = Surface::new(&context, window.clone()).map_err(|e| {
        log::error!("Failed to create surface: {}", e);
        anyhow!(e.to_string())
    })?;

    let proxy = event_loop.create_proxy();
    EVENT_PROXY.write().unwrap().replace(proxy);
    let _call_on_ret = crate::common::SimpleCallOnReturn {
        b: true,
        f: Box::new(move || {
            let _ = EVENT_PROXY.write().unwrap().take();
        }),
    };

    let mut ripples: Vec<Ripple> = Vec::new();
    let mut last_cursors: HashMap<String, Cursor> = HashMap::new();
    let mut board = Board::default();
    // The first picture is one pixel big, so that nothing flickers when the window appears.
    let mut spread = area.is_none();
    let mut looked = Instant::now();
    let mut moved = false;
    let mut tries = TRIES;
    // What is on the screen is older than what is known here.
    let mut dirty = true;
    let mut drawn: Option<Instant> = None;

    event_loop.run(move |event, _, control_flow| match event {
        Event::WindowEvent { event, .. } => match event {
            WindowEvent::CloseRequested => {
                *control_flow = ControlFlow::Exit;
            }
            WindowEvent::ScaleFactorChanged { new_inner_size, .. } => {
                // Larger text on one of the screens does not make the screens larger.
                if let Some((_, _, width, height)) = area.filter(|_| spread) {
                    *new_inner_size = PhysicalSize::new(width, height);
                }
                moved = true;
                dirty = true;
            }
            WindowEvent::Resized(_) | WindowEvent::Moved(_) => {
                moved = true;
                dirty = true;
            }
            _ => {}
        },
        Event::RedrawRequested(_) => {
            let now = Instant::now();
            drawn = Some(now);
            if !spread {
                spread = true;
                if let Some(area) = area {
                    place(handle, area);
                }
                return;
            }
            dirty = false;

            let size = window.inner_size();
            let (Some(width), Some(height)) =
                (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
            else {
                return;
            };
            if let Err(e) = surface.resize(width, height) {
                log::error!("Failed to resize surface: {}", e);
                return;
            }

            let mut buffer = match surface.buffer_mut() {
                Ok(buf) => buf,
                Err(e) => {
                    log::error!("Failed to get buffer: {}", e);
                    return;
                }
            };
            let Some(mut pixmap) = PixmapMut::from_bytes(
                bytemuck::cast_slice_mut(&mut buffer),
                width.get(),
                height.get(),
            ) else {
                log::error!("Failed to create pixmap from buffer");
                return;
            };
            pixmap.fill(Color::TRANSPARENT);

            // A screen to the left of the main one, or above it, has places below zero.
            let origin = match window.inner_position() {
                Ok(at) => (at.x as f32, at.y as f32),
                Err(_) => (0.0, 0.0),
            };
            board.draw(&mut pixmap, origin, now);

            Ripple::retain_active(&mut ripples);
            for ripple in &ripples {
                let (radius, alpha) = ripple.get_radius_alpha();

                let mut ripple_paint = Paint::default();
                // Note: The real color is bgra here.
                ripple_paint.set_color_rgba8(64, 64, 255, (alpha * 128.0) as u8);
                ripple_paint.anti_alias = true;

                let mut ripple_pb = PathBuilder::new();
                ripple_pb.push_circle(ripple.x - origin.0, ripple.y - origin.1, radius);
                if let Some(path) = ripple_pb.finish() {
                    pixmap.fill_path(
                        &path,
                        &ripple_paint,
                        FillRule::Winding,
                        Transform::identity(),
                        None,
                    );
                }
            }

            for cursor in last_cursors.values() {
                let (x, y) = (cursor.x - origin.0, cursor.y - origin.1);
                let size = 1.5f32;

                let mut pb = PathBuilder::new();
                pb.move_to(x, y);
                pb.line_to(x, y + 16.0 * size);
                pb.line_to(x + 4.0 * size, y + 13.0 * size);
                pb.line_to(x + 7.0 * size, y + 20.0 * size);
                pb.line_to(x + 9.0 * size, y + 19.0 * size);
                pb.line_to(x + 6.0 * size, y + 12.0 * size);
                pb.line_to(x + 11.0 * size, y + 12.0 * size);
                pb.close();

                if let Some(path) = pb.finish() {
                    let rgba = super::argb_to_rgba(cursor.argb);
                    let mut arrow_paint = Paint::default();
                    // Note: The real color is bgra here.
                    arrow_paint.set_color_rgba8(rgba.2, rgba.1, rgba.0, rgba.3);
                    arrow_paint.anti_alias = true;
                    pixmap.fill_path(
                        &path,
                        &arrow_paint,
                        FillRule::Winding,
                        Transform::identity(),
                        None,
                    );

                    let mut black_paint = Paint::default();
                    black_paint.set_color_rgba8(0, 0, 0, 255);
                    black_paint.anti_alias = true;
                    let mut stroke = Stroke::default();
                    stroke.width = 1.0f32;
                    pixmap.stroke_path(&path, &black_paint, &stroke, Transform::identity(), None);

                    face.as_ref().map(|face| {
                        draw_text(
                            &mut pixmap,
                            face,
                            &cursor.text,
                            x + 24.0 * size,
                            y + 24.0 * size,
                            &arrow_paint,
                            14.0f32,
                        );
                    });
                }
            }

            if let Err(e) = buffer.present() {
                log::error!("Failed to present surface: {}", e);
            }
        }
        Event::MainEventsCleared => {
            if moved {
                moved = false;
                if let Some(area) = area.filter(|area| spread && lies(handle) != Some(*area)) {
                    if tries > 0 {
                        tries -= 1;
                        place(handle, area);
                    }
                }
            }
            let now = Instant::now();
            let faded = board.tidy(now);
            let moving = !ripples.is_empty() || board.next(now).map_or(false, |at| at <= now);
            dirty = dirty || faded || moving;
            if dirty && drawn.map_or(true, |at| now >= at + FRAME) {
                window.request_redraw();
            }
        }
        Event::RedrawEventsCleared => {
            if !matches!(
                *control_flow,
                ControlFlow::Exit | ControlFlow::ExitWithCode(_)
            ) {
                let now = Instant::now();
                let frame = drawn.map_or(now, |at| at + FRAME);
                let next = if dirty || !ripples.is_empty() {
                    Some(frame)
                } else {
                    board.next(now).map(|at| at.max(frame))
                };
                *control_flow = next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil);
            }
        }
        Event::UserEvent((k, evt)) => {
            if matches!(evt, CustomEvent::Cursor(_) | CustomEvent::Draw(_))
                && looked.elapsed() >= LOOK
            {
                // A screen may have come or gone, and another window may lie above this one now.
                looked = Instant::now();
                tries = TRIES;
                if let Some(now) = screens() {
                    area = Some(now);
                    if spread {
                        place(handle, now);
                    }
                }
            }
            match evt {
                CustomEvent::Cursor(cursor) => {
                    if cursor.btns != 0 {
                        ripples.push(Ripple {
                            x: cursor.x,
                            y: cursor.y,
                            start_time: Instant::now(),
                        });
                    }
                    last_cursors.insert(k, cursor);
                }
                CustomEvent::Draw(packet) => board.take(&k, &packet, Instant::now()),
                CustomEvent::Clear => {
                    last_cursors.remove(&k);
                    board.clear(&k);
                }
                CustomEvent::Exit => {
                    *control_flow = ControlFlow::Exit;
                }
            }
            dirty = true;
        }
        _ => (),
    });
}
