// A release build has no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod popup;
mod scheduler;
mod settings;
mod winapi;

slint::include_modules!();

use scheduler::{Clock, Config, Kind, Reminder, Scheduler};
use settings::{EXERCISE_RANGE, HOURS_STEP, POPUP_RANGE, STAND_RANGE, Settings, hhmm};
use slint::{ComponentHandle, Model, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

const VERSION: &str = "0.2";
const STAND_HEADLINE: &str = "Up you get.";
const STAND_BODY: &str = "Walk around for two minutes.";
/// How often to check idle time and the clock when nothing is due sooner.
const CHECK_EVERY: Duration = Duration::from_secs(20);

#[derive(serde::Deserialize, Clone)]
struct Exercise {
    id: String,
    name: String,
    headline: String,
    body: String,
    chip: String,
    pose: String,
}

fn load_exercises() -> Vec<Exercise> {
    serde_json::from_str(include_str!("../assets/exercises.json")).expect("assets/exercises.json is valid")
}

fn pose_from_id(id: &str) -> Pose {
    match id {
        "chin-tuck" => Pose::ChinTuck,
        "shoulder-squeeze" => Pose::ShoulderSqueeze,
        "back-extension" => Pose::BackExtension,
        "chest-opener" => Pose::ChestOpener,
        "neck-stretch" => Pose::NeckStretch,
        "shoulder-rolls" => Pose::ShoulderRolls,
        "seated-twist" => Pose::SeatedTwist,
        "hip-flexor" => Pose::HipFlexor,
        "walk" => Pose::Walk,
        _ => Pose::Wave,
    }
}

struct RealClock {
    start: Instant,
}

impl Clock for RealClock {
    fn now(&self) -> Duration {
        self.start.elapsed()
    }
    fn minute_of_day(&self) -> u32 {
        winapi::local_minute_of_day()
    }
}

#[derive(Clone, Copy, Debug)]
enum Action {
    ExerciseNow,
    TogglePause,
    OpenSettings,
    Quit,
}

struct MenuItems {
    status: MenuItem,
    pause: MenuItem,
}

struct App {
    sched: Scheduler<RealClock>,
    settings: Settings,
    exercises: Vec<Exercise>,
    /// Length of one "minute" in the settings: 60 s, or 1 s with --demo.
    unit: Duration,
    tray: TrayIcon,
    menu: MenuItems,
    icon_paused: bool,
    /// The popup or toast on screen, if any.
    shown: Option<popup::Shown>,
    settings_window: Option<SettingsWindow>,
    tick: slint::Timer,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Run `f` with the app state. Not re-entrant: never call from inside another `with_app`.
fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.borrow_mut().as_mut().map(f))
}

fn scheduler_config(s: &Settings, exercises: &[Exercise], unit: Duration) -> Config {
    let mut c = Config::scaled(unit, exercises.len());
    c.stand_every = unit * s.stand_minutes;
    c.exercise_every = unit * s.exercise_minutes;
    c.working_hours = s.working_hours_only.then_some((s.work_start, s.work_end));
    c.exercises_enabled = exercises.iter().map(|e| s.exercise_enabled(&e.id)).collect();
    // Idle reset stays real-time even in demo mode, so watching a demo
    // without touching the mouse does not count as "away".
    c.idle_reset = Duration::from_secs(5 * 60);
    c
}

fn tray_icon(paused: bool) -> Option<Icon> {
    Icon::from_resource(if paused { 2 } else { 1 }, Some(winapi::small_icon_size())).ok()
}

fn main() {
    let demo = std::env::args().any(|a| a == "--demo");
    let Some(instance) = winapi::single_instance() else {
        // Already running: launching it again (e.g. from the Start menu) opens Settings there.
        winapi::signal_open_settings();
        return;
    };
    winapi::enable_per_monitor_dpi();

    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .with_winit_window_attributes_hook(|attrs| {
            use slint::winit_030::winit::platform::windows::WindowAttributesExtWindows;
            if popup::CREATING_POPUP.get() {
                attrs.with_active(false).with_skip_taskbar(true).with_resizable(false)
            } else {
                attrs
            }
        })
        .select()
        .expect("no Slint backend");

    let mut settings = Settings::load();
    // The installer or the user may have changed the Run key; it is the truth.
    settings.start_with_windows = winapi::autostart_enabled();
    let exercises = load_exercises();
    let unit = if demo { Duration::from_secs(1) } else { Duration::from_secs(60) };
    // std's hasher keys are random per run: a fresh exercise shuffle every launch.
    let seed = std::hash::BuildHasher::hash_one(&std::hash::RandomState::new(), Instant::now());
    let sched = Scheduler::new(
        scheduler_config(&settings, &exercises, unit),
        RealClock { start: Instant::now() },
        seed,
    );

    let status = MenuItem::new("", false, None);
    let exercise_now = MenuItem::new("Show an exercise now", true, None);
    let pause = MenuItem::new("Pause for 1 hour", true, None);
    let settings_item = MenuItem::new("Settings", true, None);
    let quit = MenuItem::new("Quit HealthPopup", true, None);
    let menu = Menu::new();
    let _ = menu.append_items(&[
        &status,
        &PredefinedMenuItem::separator(),
        &exercise_now,
        &pause,
        &PredefinedMenuItem::separator(),
        &settings_item,
        &quit,
    ]);
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip(if demo { "HealthPopup (demo)" } else { "HealthPopup" })
        .with_icon(tray_icon(false).expect("tray icon resource"))
        .build()
        .expect("could not create the tray icon");

    let ids = [
        (exercise_now.id().clone(), Action::ExerciseNow),
        (pause.id().clone(), Action::TogglePause),
        (settings_item.id().clone(), Action::OpenSettings),
        (quit.id().clone(), Action::Quit),
    ];
    MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
        if let Some((_, action)) = ids.iter().find(|(id, _)| *id == e.id) {
            let action = *action;
            let _ = slint::invoke_from_event_loop(move || handle(action));
        }
    })));

    APP.with(|a| {
        *a.borrow_mut() = Some(App {
            sched,
            settings,
            exercises,
            unit,
            tray,
            menu: MenuItems { status, pause },
            icon_paused: false,
            shown: None,
            settings_window: None,
            tick: slint::Timer::default(),
        })
    });
    tick();
    instance.on_open_settings(|| {
        let _ = slint::invoke_from_event_loop(open_settings);
    });
    if std::env::args().any(|a| a == "--settings") {
        open_settings();
    }
    slint::run_event_loop_until_quit().expect("event loop failed");
    APP.with(|a| a.borrow_mut().take());
}

fn handle(action: Action) {
    match action {
        Action::ExerciseNow => {
            if let Some(Some(r)) = with_app(|app| if app.shown.is_none() { app.sched.exercise_now() } else { None }) {
                show(r);
            }
        }
        Action::TogglePause => {
            with_app(|app| if app.sched.is_paused() { app.sched.resume() } else { app.sched.pause() });
        }
        Action::OpenSettings => open_settings(),
        Action::Quit => {
            let _ = slint::quit_event_loop();
            return;
        }
    }
    tick();
}

/// Check whether a reminder is due, refresh the tray, and schedule the next check.
fn tick() {
    let reminder = with_app(|app| {
        let mut due = None;
        if app.shown.is_none() {
            let quiet = app.settings.quiet_in_full_screen && winapi::quiet_now();
            due = app.sched.tick(winapi::idle_time(), quiet);
        }
        refresh_tray(app);
        let next = app.sched.next_due().map(|(_, d)| d).unwrap_or(CHECK_EVERY);
        let check = if app.unit < Duration::from_secs(60) { Duration::from_secs(1) } else { CHECK_EVERY };
        // A reminder that is due but held (full screen, away, off hours) is
        // re-checked on the normal cycle, not in a tight loop.
        let wait = if next.is_zero() { check } else { next.clamp(Duration::from_millis(500), check) };
        app.tick.start(slint::TimerMode::SingleShot, wait, tick);
        due
    })
    .flatten();
    if let Some(r) = reminder {
        show(r);
    }
}

fn refresh_tray(app: &mut App) {
    let paused = app.sched.is_paused();
    let status = if let Some(left) = app.sched.pause_left() {
        let until = winapi::local_minute_of_day() + left.as_secs().div_ceil(60) as u32;
        format!("Paused until {}", hhmm(until % (24 * 60)))
    } else if app.settings.working_hours_only && !in_hours(&app.settings) {
        format!("Off until {}", hhmm(app.settings.work_start))
    } else if let Some((kind, left)) = app.sched.next_due() {
        let what = if kind == Kind::Stand { "stand up" } else { "exercise" };
        let units = left.as_secs().div_ceil(app.unit.as_secs()).max(1);
        let unit = if app.unit.as_secs() == 60 { "min" } else { "s" };
        format!("Next: {what} in {units} {unit}")
    } else {
        String::new()
    };
    app.menu.status.set_text(status);
    app.menu.pause.set_text(if paused { "Resume reminders" } else { "Pause for 1 hour" });
    if paused != app.icon_paused {
        app.icon_paused = paused;
        let _ = app.tray.set_icon(tray_icon(paused));
    }
}

fn in_hours(s: &Settings) -> bool {
    let m = winapi::local_minute_of_day();
    let (a, b) = (s.work_start, s.work_end);
    if a <= b { m >= a && m < b } else { m >= a || m < b }
}

fn show(r: Reminder) {
    let Some((content, display)) = with_app(|app| {
        let content = match r {
            Reminder::Stand => popup::Content {
                exercise: false,
                headline: STAND_HEADLINE.into(),
                body: STAND_BODY.into(),
                chip: String::new(),
                pose: Pose::Wave,
            },
            Reminder::Exercise(i) => {
                let e = &app.exercises[i];
                popup::Content {
                    exercise: true,
                    headline: e.headline.clone(),
                    body: e.body.clone(),
                    chip: e.chip.clone(),
                    pose: pose_from_id(&e.pose),
                }
            }
        };
        (content, Duration::from_secs(app.settings.popup_seconds as u64))
    }) else {
        return;
    };
    let shown = popup::show_reminder(&content, display, move |outcome| popup_ended(r, outcome));
    with_app(|app| app.shown = shown);
}

fn popup_ended(r: Reminder, outcome: popup::Outcome) {
    // Take the window out first and drop it after the borrow ends.
    let old = with_app(|app| {
        if outcome == popup::Outcome::Snooze {
            app.sched.snooze(r);
        }
        app.shown.take()
    });
    drop(old);
    if outcome == popup::Outcome::Snooze {
        let toast = popup::show_snooze_toast(|| {
            let old = with_app(|app| app.shown.take());
            drop(old);
            tick();
        });
        with_app(|app| app.shown = toast);
    } else {
        tick();
    }
}

// ---------- Settings window ----------

fn open_settings() {
    let existing = with_app(|app| app.settings_window.as_ref().map(|w| w.as_weak())).flatten();
    if let Some(w) = existing.and_then(|w| w.upgrade()) {
        let _ = w.show();
        winapi::bring_to_front(w.window());
        return;
    }
    let Ok(w) = SettingsWindow::new() else { return };
    w.set_version(VERSION.into());
    if let Some((work, scale)) = winapi::active_work_area() {
        let avail = (work.bottom - work.top) as f32 / scale - 48.0;
        w.set_fit_height(avail.min(835.0));
    }
    w.on_step(|field, delta| change_settings(|s| step_setting(s, &field, delta)));
    w.on_toggle(|field| {
        change_settings(|s| match field.as_str() {
            "hours-only" => s.working_hours_only = !s.working_hours_only,
            "quiet" => s.quiet_in_full_screen = !s.quiet_in_full_screen,
            "autostart" => s.start_with_windows = !s.start_with_windows,
            _ => {}
        })
    });
    w.on_exercise_toggled(|i| {
        let Some(id) = with_app(|app| app.exercises.get(i as usize).map(|e| e.id.clone())).flatten() else { return };
        change_settings(|s| {
            let on = s.exercise_enabled(&id);
            s.set_exercise_enabled(&id, !on);
        })
    });
    w.window().on_close_requested(|| {
        // Free the window once it has closed.
        let _ = slint::invoke_from_event_loop(|| {
            let old = with_app(|app| app.settings_window.take());
            drop(old);
        });
        slint::CloseRequestResponse::HideWindow
    });
    with_app(|app| fill_settings_window(&w, app));
    let _ = w.show();
    winapi::bring_to_front(w.window());
    with_app(|app| app.settings_window = Some(w));
}

fn step_setting(s: &mut Settings, field: &str, delta: i32) {
    let step = |v: u32, (lo, hi, by): (u32, u32, u32)| (v as i32 + delta * by as i32).clamp(lo as i32, hi as i32) as u32;
    let day = 24 * 60;
    let shift = |m: u32| ((m as i32 + delta * HOURS_STEP as i32).rem_euclid(day)) as u32;
    match field {
        "stand" => s.stand_minutes = step(s.stand_minutes, STAND_RANGE),
        "exercise" => s.exercise_minutes = step(s.exercise_minutes, EXERCISE_RANGE),
        "popup" => s.popup_seconds = step(s.popup_seconds, POPUP_RANGE),
        "start" => s.work_start = shift(s.work_start),
        "end" => s.work_end = shift(s.work_end),
        _ => {}
    }
}

/// Apply a change to the settings, save it, and update everything that depends on it.
fn change_settings(f: impl FnOnce(&mut Settings)) {
    with_app(|app| {
        let before = app.settings.clone();
        f(&mut app.settings);
        if app.settings == before {
            return;
        }
        if app.settings.start_with_windows != before.start_with_windows
            && winapi::set_autostart(app.settings.start_with_windows).is_err()
        {
            app.settings.start_with_windows = winapi::autostart_enabled();
        }
        let _ = app.settings.save();
        let cfg = scheduler_config(&app.settings, &app.exercises, app.unit);
        app.sched.set_config(cfg);
        if let Some(w) = &app.settings_window {
            fill_settings_window(w, app);
        }
    });
    tick();
}

fn fill_settings_window(w: &SettingsWindow, app: &App) {
    let s = &app.settings;
    w.set_stand_value(format!("{} min", s.stand_minutes).into());
    w.set_exercise_value(format!("{} min", s.exercise_minutes).into());
    w.set_popup_value(format!("{} s", s.popup_seconds).into());
    w.set_hours_only(s.working_hours_only);
    w.set_work_start(hhmm(s.work_start).into());
    w.set_work_end(hhmm(s.work_end).into());
    w.set_quiet_full_screen(s.quiet_in_full_screen);
    w.set_autostart(s.start_with_windows);
    let items: Vec<ExerciseItem> = app
        .exercises
        .iter()
        .map(|e| ExerciseItem { name: e.name.as_str().into(), on: s.exercise_enabled(&e.id) })
        .collect();
    let model = w.get_exercises();
    if model.row_count() == items.len() {
        for (i, item) in items.into_iter().enumerate() {
            model.set_row_data(i, item);
        }
    } else {
        w.set_exercises(Rc::new(VecModel::from(items)).into());
    }
}
