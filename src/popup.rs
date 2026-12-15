//! Showing a reminder popup or the snoozed toast, driving its time-based motion,
//! and destroying the window once it has left so idle memory stays low.
//!
//! Slint animates the enter, exit and Pip's pop (see ui/popup.slint). A 40 ms
//! timer, alive only while a window is up, drives what Slint cannot: the timer
//! rule (it pauses while hovered), Pip's short pose loop (a flipbook, since the
//! software renderer cannot rotate) and, with "Animation effects" off, the fades.

use crate::winapi;
use crate::{Popup, Pose, SnoozeToast};
use slint::ComponentHandle;
use slint::winit_030::{WinitWindowAccessor, winit};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_millis(40);
const ENTER: Duration = Duration::from_millis(280);
const EXIT: Duration = Duration::from_millis(200);
const FADE: f32 = 200.0; // ms, reduced-motion fades
const LOOP_START: f32 = 500.0; // ms after the card arrives, as in the preview

// Window margins around the card, matching PopupFrame in ui/popup.slint.
const MARGIN_LEFT: f32 = 24.0;
const MARGIN_TOP: f32 = 16.0;
const MARGIN_RIGHT: f32 = 16.0;
const CARD_W: f32 = 400.0;
/// The card sits this far from the top and right of the work area.
const EDGE: f32 = 16.0;

thread_local! {
    /// Set while a popup window is being created, so the winit attributes hook
    /// in main.rs knows to make it inactive and taskbar-less.
    pub static CREATING_POPUP: Cell<bool> = const { Cell::new(false) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    Snooze,
    TimedOut,
}

/// What to show in a reminder popup.
pub struct Content {
    pub exercise: bool,
    pub headline: String,
    pub body: String,
    pub chip: String,
    pub pose: Pose,
}

/// A popup or toast on screen. Dropping it closes the window.
pub struct Shown {
    _timer: slint::Timer,
    window: Window,
}

enum Window {
    Popup(Popup),
    Toast(SnoozeToast),
}

impl Drop for Shown {
    fn drop(&mut self) {
        let _ = match &self.window {
            Window::Popup(p) => p.hide(),
            Window::Toast(t) => t.hide(),
        };
    }
}

struct Anim {
    shown_at: Instant,
    last: Instant,
    /// Time the popup has been visible and not hovered, after the enter.
    drained: Duration,
    display: Duration,
    leaving: Option<(Instant, Outcome)>,
    reduced: bool,
}

impl Anim {
    fn new(display: Duration) -> Self {
        let now = Instant::now();
        Anim { shown_at: now, last: now, drained: Duration::ZERO, display, leaving: None, reduced: reduced_motion() }
    }
    fn leave(&mut self, outcome: Outcome) {
        if self.leaving.is_none() {
            self.leaving = Some((Instant::now(), outcome));
        }
    }
    /// Opacity for reduced motion: fade in, then fade out when leaving.
    fn fade(&self, now: Instant) -> f32 {
        match self.leaving {
            Some((at, _)) => 1.0 - ms(now - at) / FADE,
            None => ms(now - self.shown_at) / FADE,
        }
        .clamp(0.0, 1.0)
    }
}

/// Windows "Animation effects" off, or HEALTHPOPUP_REDUCED_MOTION=1 (to try
/// the reduced-motion path without changing the system setting).
fn reduced_motion() -> bool {
    !winapi::animations_enabled() || std::env::var_os("HEALTHPOPUP_REDUCED_MOTION").is_some_and(|v| v == "1")
}

fn ms(d: Duration) -> f32 {
    d.as_secs_f32() * 1000.0
}

/// Show a reminder. `on_end` runs once, after the popup has left the screen.
pub fn show_reminder(content: &Content, display: Duration, on_end: impl FnOnce(Outcome) + 'static) -> Option<Shown> {
    let creating = CreatingPopup::start();
    let popup = create(Popup::new)?;
    popup.set_exercise(content.exercise);
    popup.set_headline(content.headline.as_str().into());
    popup.set_body(content.body.as_str().into());
    popup.set_chip(content.chip.as_str().into());
    popup.set_pose(content.pose);

    let anim = Rc::new(RefCell::new(Anim::new(display)));
    popup.set_reduced_motion(anim.borrow().reduced);
    popup.set_fade(if anim.borrow().reduced { 0.0 } else { 1.0 });
    {
        let a = anim.clone();
        popup.on_done(move || a.borrow_mut().leave(Outcome::Done));
        let a = anim.clone();
        popup.on_snooze(move || a.borrow_mut().leave(Outcome::Snooze));
    }

    place_and_show(popup.window(), MARGIN_LEFT + CARD_W + MARGIN_RIGHT, || popup.show())?;
    drop(creating);
    popup.set_phase(1);

    let weak = popup.as_weak();
    let pose = content.pose;
    let on_end = Cell::new(Some(on_end));
    let styled = Cell::new(try_make_popup(popup.window()));
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, FRAME, move || {
        let Some(p) = weak.upgrade() else { return };
        if !styled.get() {
            styled.set(try_make_popup(p.window()));
        }
        let now = Instant::now();
        let mut a = anim.borrow_mut();
        let dt = now - a.last;
        a.last = now;
        let hovered = p.get_hovered();

        if a.leaving.is_none() {
            if now - a.shown_at >= ENTER && !hovered {
                a.drained += dt;
            }
            if a.drained >= a.display {
                a.leave(Outcome::TimedOut);
            }
        }
        p.set_remaining(1.0 - a.drained.as_secs_f32() / a.display.as_secs_f32());

        if a.reduced {
            p.set_fade(a.fade(now));
        } else {
            let m = pose_motion(pose, ms(now - a.shown_at) - LOOP_START);
            p.set_pip_frame(m.frame);
            p.set_pip_bob(m.bob);
            p.set_pip_arms_x(m.arms_x);
            p.set_pip_arms_y(m.arms_y);
        }

        if let Some((at, outcome)) = a.leaving {
            p.set_phase(2);
            if now - at >= EXIT {
                let _ = p.hide();
                if let Some(f) = on_end.take() {
                    drop(a);
                    // Let the caller drop the window outside this timer callback.
                    slint::Timer::single_shot(Duration::ZERO, move || f(outcome));
                }
            }
        }
    });
    Some(Shown { _timer: timer, window: Window::Popup(popup) })
}

/// "Back in 10 minutes." for two seconds.
pub fn show_snooze_toast(on_end: impl FnOnce() + 'static) -> Option<Shown> {
    let creating = CreatingPopup::start();
    let toast = create(SnoozeToast::new)?;
    let anim = Rc::new(RefCell::new(Anim::new(Duration::from_secs(2))));
    toast.set_reduced_motion(anim.borrow().reduced);
    toast.set_fade(if anim.borrow().reduced { 0.0 } else { 1.0 });
    let width = MARGIN_LEFT + toast.get_card_width() + MARGIN_RIGHT;
    place_and_show(toast.window(), width, || toast.show())?;
    drop(creating);
    toast.set_phase(1);

    let weak = toast.as_weak();
    let on_end = Cell::new(Some(on_end));
    let styled = Cell::new(try_make_popup(toast.window()));
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, FRAME, move || {
        let Some(t) = weak.upgrade() else { return };
        if !styled.get() {
            styled.set(try_make_popup(t.window()));
        }
        let now = Instant::now();
        let mut a = anim.borrow_mut();
        if a.leaving.is_none() && now - a.shown_at >= a.display {
            a.leave(Outcome::TimedOut);
        }
        if a.reduced {
            t.set_fade(a.fade(now));
        }
        if let Some((at, _)) = a.leaving {
            t.set_phase(2);
            if now - at >= EXIT {
                let _ = t.hide();
                if let Some(f) = on_end.take() {
                    slint::Timer::single_shot(Duration::ZERO, f);
                }
            }
        }
    });
    Some(Shown { _timer: timer, window: Window::Toast(toast) })
}

/// Marks "a popup window is being made" until dropped. Slint may create the
/// winit window at construction, at a layout query or at show, so the flag
/// covers the whole span from `new()` to after `show()`.
struct CreatingPopup;
impl CreatingPopup {
    fn start() -> Self {
        CREATING_POPUP.set(true);
        CreatingPopup
    }
}
impl Drop for CreatingPopup {
    fn drop(&mut self) {
        CREATING_POPUP.set(false);
    }
}

fn create<T>(new: impl FnOnce() -> Result<T, slint::PlatformError>) -> Option<T> {
    new().ok()
}

/// Put the window's card 16 px from the top-right of the active monitor's work
/// area, show it without taking focus, and make it a no-activate topmost popup.
fn place_and_show(
    window: &slint::Window,
    logical_width: f32,
    show: impl FnOnce() -> Result<(), slint::PlatformError>,
) -> Option<()> {
    if let Some((work, scale)) = winapi::active_work_area() {
        let x = work.right - ((logical_width - MARGIN_RIGHT + EDGE) * scale).round() as i32;
        let y = work.top + ((EDGE - MARGIN_TOP) * scale).round() as i32;
        window.set_position(slint::PhysicalPosition::new(x, y));
    }
    show().ok()?;
    Some(())
}

/// Apply the no-activate popup styles once winit has created the window
/// (Slint creates it a moment after `show()`). Returns true when done.
fn try_make_popup(window: &slint::Window) -> bool {
    window
        .with_winit_window(|w: &winit::window::Window| {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(h) = w.window_handle()
                && let RawWindowHandle::Win32(h) = h.as_raw()
            {
                winapi::make_popup(h.hwnd.get() as _);
                return true;
            }
            false
        })
        .unwrap_or(false)
}

/// Pip's pose loop at time `t` ms after it starts: 2-3 cycles of one part, then still.
#[derive(Debug, Default, PartialEq)]
pub struct Motion {
    pub frame: i32,
    pub bob: f32,
    pub arms_x: f32,
    pub arms_y: f32,
}

pub fn pose_motion(pose: Pose, t: f32) -> Motion {
    // Triangle wave 0 -> 1 -> 0 per cycle, eased; zero outside the loop.
    let swing = |cycle: f32, cycles: f32| -> f32 {
        if t <= 0.0 || t >= cycle * cycles {
            return 0.0;
        }
        let x = (t % cycle) / cycle * 2.0;
        ease_in_out(if x <= 1.0 { x } else { 2.0 - x })
    };
    let mut m = Motion::default();
    match pose {
        // arm-right swings out to 16 degrees and back, 300 ms each way, 3 times.
        Pose::Wave => m.frame = (swing(600.0, 3.0) * 4.0).round() as i32,
        // The torso rocks +-4 degrees, twice.
        Pose::NeckStretch | Pose::SeatedTwist => {
            let cycle = 1200.0;
            if t > 0.0 && t < cycle * 2.0 {
                let deg = 4.0 * (t / cycle * std::f32::consts::TAU).sin();
                m.frame = match (deg / 2.0).round() as i32 {
                    -2 => 1,
                    -1 => 2,
                    1 => 3,
                    2 => 4,
                    _ => 0,
                };
            }
        }
        Pose::ShoulderSqueeze => m.arms_x = 3.0 * swing(700.0, 3.0),
        Pose::ShoulderRolls => m.arms_y = 3.0 * swing(800.0, 3.0),
        Pose::Snooze => {}
        // The others: a gentle 2 px bob.
        _ => m.bob = 2.0 * swing(800.0, 3.0),
    }
    m
}

/// cubic-bezier(0.45, 0, 0.55, 1), the spec's in-out easing for pose loops.
fn ease_in_out(x: f32) -> f32 {
    let (x1, y1, x2, y2) = (0.45f32, 0.0f32, 0.55f32, 1.0f32);
    let bez = |a: f32, b: f32, s: f32| 3.0 * a * s * (1.0 - s).powi(2) + 3.0 * b * s * s * (1.0 - s) + s.powi(3);
    // Solve bez_x(s) = x by bisection (monotonic in s), then return bez_y(s).
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..20 {
        let mid = (lo + hi) / 2.0;
        if bez(x1, x2, mid) < x { lo = mid } else { hi = mid }
    }
    bez(y1, y2, (lo + hi) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_runs_from_0_to_1_through_the_middle() {
        assert!(ease_in_out(0.0).abs() < 1e-3);
        assert!((ease_in_out(1.0) - 1.0).abs() < 1e-3);
        assert!((ease_in_out(0.5) - 0.5).abs() < 1e-3);
        assert!(ease_in_out(0.25) < 0.25);
    }

    #[test]
    fn wave_reaches_full_swing_then_holds_still() {
        assert_eq!(pose_motion(Pose::Wave, -100.0).frame, 0);
        assert_eq!(pose_motion(Pose::Wave, 300.0).frame, 4);
        assert_eq!(pose_motion(Pose::Wave, 600.0).frame, 0);
        assert_eq!(pose_motion(Pose::Wave, 5000.0), Motion::default());
    }

    #[test]
    fn rocking_uses_both_sides() {
        let frames: Vec<i32> = (0..24).map(|k| pose_motion(Pose::NeckStretch, k as f32 * 100.0).frame).collect();
        for f in 1..=4 {
            assert!(frames.contains(&f), "frame {f} missing from {frames:?}");
        }
        assert_eq!(pose_motion(Pose::NeckStretch, 3000.0).frame, 0);
    }

    #[test]
    fn exercises_bob_gently() {
        let m = pose_motion(Pose::ChinTuck, 400.0);
        assert!((m.bob - 2.0).abs() < 1e-3);
        assert_eq!(pose_motion(Pose::ChinTuck, 4000.0).bob, 0.0);
    }
}
