//! When to show which reminder. Pure logic: no Win32, no UI, and time comes
//! from an injectable [`Clock`], so every rule is unit-tested on a fake clock.

use std::time::Duration;

/// Where the scheduler gets the time from.
pub trait Clock {
    /// Monotonic time since some fixed start.
    fn now(&self) -> Duration;
    /// Local wall-clock time as minutes after midnight (0..1440), for working hours.
    fn minute_of_day(&self) -> u32;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Stand,
    Exercise,
}

/// A reminder to show. `Exercise` carries the index into the exercise list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reminder {
    Stand,
    Exercise(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub stand_every: Duration,
    pub exercise_every: Duration,
    /// Idle this long (no keyboard or mouse) counts as "got up": both timers restart.
    pub idle_reset: Duration,
    pub snooze: Duration,
    pub pause: Duration,
    /// When the stand-up and the exercise fall due within this window, they are "together".
    pub together_window: Duration,
    /// How far the exercise is pushed back when it collides with the stand-up.
    pub together_push: Duration,
    /// Only remind between these minutes of the day (start inclusive, end exclusive).
    pub working_hours: Option<(u32, u32)>,
    /// One flag per exercise, in list order.
    pub exercises_enabled: Vec<bool>,
}

impl Config {
    #[cfg_attr(not(test), allow(dead_code))]
    const MIN: u64 = 60;

    /// Real-world defaults from PRODUCT.md.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn standard(exercise_count: usize) -> Self {
        Self::scaled(Duration::from_secs(Self::MIN), exercise_count)
    }

    /// Every "minute" of the defaults lasts `unit` (demo mode uses one second).
    pub fn scaled(unit: Duration, exercise_count: usize) -> Self {
        Config {
            stand_every: unit * 30,
            exercise_every: unit * 20,
            idle_reset: unit * 5,
            snooze: unit * 10,
            pause: unit * 60,
            together_window: unit * 2,
            together_push: unit * 5,
            working_hours: None,
            exercises_enabled: vec![true; exercise_count],
        }
    }
}

pub struct Scheduler<C: Clock> {
    clock: C,
    cfg: Config,
    next_stand: Duration,
    next_exercise: Duration,
    /// Index to start looking from for the next exercise in rotation.
    rotation: usize,
    /// A snoozed exercise comes back as itself, not as the next in rotation.
    repeat_exercise: Option<usize>,
    paused_until: Option<Duration>,
    /// The user has been idle past `idle_reset`; timers restart when they return.
    away: bool,
    /// Outside working hours; timers restart when the hours begin.
    off_hours: bool,
}

impl<C: Clock> Scheduler<C> {
    pub fn new(cfg: Config, clock: C) -> Self {
        let now = clock.now();
        let mut s = Scheduler {
            clock,
            cfg,
            next_stand: now,
            next_exercise: now,
            rotation: 0,
            repeat_exercise: None,
            paused_until: None,
            away: false,
            off_hours: false,
        };
        s.restart(now);
        s
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn config(&self) -> &Config {
        &self.cfg
    }

    /// Apply new settings. Changed intervals restart both timers from now.
    pub fn set_config(&mut self, cfg: Config) {
        let intervals_changed =
            cfg.stand_every != self.cfg.stand_every || cfg.exercise_every != self.cfg.exercise_every;
        let exercises_were_off = !self.exercises_on();
        self.cfg = cfg;
        let now = self.clock.now();
        if intervals_changed {
            self.restart(now);
        } else if exercises_were_off && self.exercises_on() {
            self.next_exercise = now + self.cfg.exercise_every;
        }
        if self.repeat_exercise.is_some_and(|i| !self.enabled(i)) {
            self.repeat_exercise = None;
        }
    }

    /// Call regularly. `idle` is the time since the last keyboard or mouse input;
    /// `quiet` is true while a full-screen app or presentation is running.
    /// Returns the reminder to show now, if any.
    pub fn tick(&mut self, idle: Duration, quiet: bool) -> Option<Reminder> {
        let now = self.clock.now();

        if let Some(until) = self.paused_until {
            if now < until {
                return None;
            }
            self.paused_until = None;
            self.restart(until);
        }

        if !self.in_working_hours() {
            self.off_hours = true;
            return None;
        }
        if self.off_hours {
            self.off_hours = false;
            self.restart(now);
            return None;
        }

        if idle >= self.cfg.idle_reset {
            self.away = true;
            return None;
        }
        if self.away {
            self.away = false;
            self.restart(now.saturating_sub(idle));
            return None;
        }

        if quiet {
            return None;
        }

        let exercises_on = self.exercises_on();
        let stand_due = now >= self.next_stand;
        let exercise_due = exercises_on && now >= self.next_exercise;
        let window = self.cfg.together_window;

        if stand_due || (exercise_due && self.next_stand <= now + window) {
            self.next_stand = now + self.cfg.stand_every;
            if exercises_on && self.next_exercise <= now + window {
                self.next_exercise = now + self.cfg.together_push;
            }
            return Some(Reminder::Stand);
        }
        if exercise_due {
            self.next_exercise = now + self.cfg.exercise_every;
            return self.take_exercise();
        }
        None
    }

    /// The user pressed Snooze: the same reminder comes back after the snooze time.
    pub fn snooze(&mut self, r: Reminder) {
        let at = self.clock.now() + self.cfg.snooze;
        match r {
            Reminder::Stand => self.next_stand = at,
            Reminder::Exercise(i) => {
                self.next_exercise = at;
                self.repeat_exercise = Some(i);
            }
        }
    }

    /// Pause all reminders for the configured pause time.
    pub fn pause(&mut self) {
        self.paused_until = Some(self.clock.now() + self.cfg.pause);
    }

    /// End a pause early. Both timers restart from now.
    pub fn resume(&mut self) {
        if self.paused_until.take().is_some() {
            self.restart(self.clock.now());
        }
    }

    pub fn is_paused(&self) -> bool {
        self.pause_left().is_some()
    }

    /// Time left in the current pause.
    pub fn pause_left(&self) -> Option<Duration> {
        let now = self.clock.now();
        self.paused_until.filter(|&u| u > now).map(|u| u - now)
    }

    /// "Show an exercise now" from the tray: the next exercise in rotation,
    /// and the exercise timer restarts from now. None if every exercise is off.
    pub fn exercise_now(&mut self) -> Option<Reminder> {
        let r = self.take_exercise()?;
        self.next_exercise = self.clock.now() + self.cfg.exercise_every;
        Some(r)
    }

    /// The next reminder due and how long until it is due.
    pub fn next_due(&self) -> Option<(Kind, Duration)> {
        if self.is_paused() {
            return None;
        }
        let now = self.clock.now();
        let stand = (Kind::Stand, self.next_stand.saturating_sub(now));
        if !self.exercises_on() {
            return Some(stand);
        }
        let exercise = (Kind::Exercise, self.next_exercise.saturating_sub(now));
        Some(if exercise.1 < stand.1 { exercise } else { stand })
    }

    fn restart(&mut self, from: Duration) {
        self.next_stand = from + self.cfg.stand_every;
        self.next_exercise = from + self.cfg.exercise_every;
    }

    fn enabled(&self, i: usize) -> bool {
        self.cfg.exercises_enabled.get(i).copied().unwrap_or(false)
    }

    fn exercises_on(&self) -> bool {
        self.cfg.exercises_enabled.iter().any(|&e| e)
    }

    fn take_exercise(&mut self) -> Option<Reminder> {
        if let Some(i) = self.repeat_exercise.take() {
            return Some(Reminder::Exercise(i));
        }
        let n = self.cfg.exercises_enabled.len();
        let i = (0..n).map(|k| (self.rotation + k) % n).find(|&i| self.enabled(i))?;
        self.rotation = i + 1;
        Some(Reminder::Exercise(i))
    }

    fn in_working_hours(&self) -> bool {
        let Some((start, end)) = self.cfg.working_hours else { return true };
        let m = self.clock.minute_of_day();
        if start <= end { m >= start && m < end } else { m >= start || m < end }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    const MIN: Duration = Duration::from_secs(60);
    const SEC: Duration = Duration::from_secs(1);
    const N: usize = 8;

    #[derive(Clone, Default)]
    struct FakeClock {
        t: Rc<Cell<Duration>>,
        start_minute: Rc<Cell<u32>>,
    }
    impl FakeClock {
        fn advance(&self, d: Duration) {
            self.t.set(self.t.get() + d);
        }
    }
    impl Clock for FakeClock {
        fn now(&self) -> Duration {
            self.t.get()
        }
        fn minute_of_day(&self) -> u32 {
            (self.start_minute.get() + (self.t.get().as_secs() / 60) as u32) % 1440
        }
    }

    fn setup() -> (Scheduler<FakeClock>, FakeClock) {
        setup_with(Config::standard(N))
    }
    fn setup_with(cfg: Config) -> (Scheduler<FakeClock>, FakeClock) {
        let clock = FakeClock::default();
        clock.start_minute.set(10 * 60); // 10:00
        (Scheduler::new(cfg, clock.clone()), clock)
    }

    /// Advance minute by minute, ticking as an active user would; collect what fires and when.
    fn run(s: &mut Scheduler<FakeClock>, c: &FakeClock, minutes: u32) -> Vec<(u32, Reminder)> {
        let mut out = vec![];
        let start = c.now().as_secs() / 60;
        for _ in 0..minutes {
            c.advance(MIN);
            if let Some(r) = s.tick(SEC, false) {
                out.push(((c.now().as_secs() / 60 - start) as u32, r));
            }
        }
        out
    }

    #[test]
    fn stand_up_every_30_and_exercise_every_20() {
        let (mut s, c) = setup();
        let fired = run(&mut s, &c, 59);
        assert_eq!(
            fired,
            vec![(20, Reminder::Exercise(0)), (30, Reminder::Stand), (40, Reminder::Exercise(1))]
        );
    }

    #[test]
    fn nothing_fires_early() {
        let (mut s, c) = setup();
        c.advance(19 * MIN + 59 * SEC);
        assert_eq!(s.tick(SEC, false), None);
    }

    #[test]
    fn when_both_fall_due_together_stand_wins_and_exercise_moves_back_5_min() {
        let (mut s, c) = setup();
        let fired = run(&mut s, &c, 70);
        assert_eq!(&fired[3..], &[(60, Reminder::Stand), (65, Reminder::Exercise(2))]);
    }

    #[test]
    fn exercise_due_just_before_a_stand_up_counts_as_together() {
        let mut cfg = Config::standard(N);
        cfg.exercise_every = 29 * MIN;
        let (mut s, c) = setup_with(cfg);
        let fired = run(&mut s, &c, 36);
        assert_eq!(fired, vec![(29, Reminder::Stand), (34, Reminder::Exercise(0))]);
    }

    #[test]
    fn idle_for_5_min_resets_both_timers_from_when_the_user_came_back() {
        let (mut s, c) = setup();
        c.advance(15 * MIN);
        assert_eq!(s.tick(SEC, false), None);
        // Away for 10 minutes; nothing fires meanwhile, even when due.
        for i in 1..=10 {
            c.advance(MIN);
            assert_eq!(s.tick(i * MIN, false), None);
        }
        // Came back 30 s ago.
        c.advance(MIN);
        assert_eq!(s.tick(30 * SEC, false), None);
        // Timers restart from the return (minute 25.5).
        assert_eq!(s.next_due(), Some((Kind::Exercise, 20 * MIN - 30 * SEC)));
        c.advance(20 * MIN - 31 * SEC);
        assert_eq!(s.tick(SEC, false), None);
        c.advance(SEC);
        assert_eq!(s.tick(SEC, false), Some(Reminder::Exercise(0)));
    }

    #[test]
    fn idle_under_5_min_changes_nothing() {
        let (mut s, c) = setup();
        c.advance(20 * MIN);
        assert_eq!(s.tick(4 * MIN, false), Some(Reminder::Exercise(0)));
    }

    #[test]
    fn snooze_brings_the_same_reminder_back_after_10_min() {
        let (mut s, c) = setup();
        let fired = run(&mut s, &c, 20);
        assert_eq!(fired, vec![(20, Reminder::Exercise(0))]);
        s.snooze(Reminder::Exercise(0));
        let fired = run(&mut s, &c, 10);
        // Minute 30: stand and the snoozed exercise collide; stand first.
        assert_eq!(fired, vec![(10, Reminder::Stand)]);
        let fired = run(&mut s, &c, 5);
        assert_eq!(fired, vec![(5, Reminder::Exercise(0))]);
    }

    #[test]
    fn snoozed_stand_up_returns_in_10_min() {
        let (mut s, c) = setup();
        c.advance(30 * MIN);
        // Both overdue at once: the stand-up shows, the exercise moves back 5 min.
        assert_eq!(s.tick(SEC, false), Some(Reminder::Stand));
        s.snooze(Reminder::Stand);
        assert_eq!(s.next_due(), Some((Kind::Exercise, 5 * MIN)));
        c.advance(5 * MIN);
        assert_eq!(s.tick(SEC, false), Some(Reminder::Exercise(0)));
        c.advance(5 * MIN);
        assert_eq!(s.tick(SEC, false), Some(Reminder::Stand));
    }

    #[test]
    fn pause_silences_for_an_hour_then_timers_restart() {
        let (mut s, c) = setup();
        c.advance(10 * MIN);
        s.pause();
        assert!(s.is_paused());
        assert_eq!(s.pause_left(), Some(60 * MIN));
        let fired = run(&mut s, &c, 60);
        assert!(fired.is_empty());
        assert!(!s.is_paused());
        let fired = run(&mut s, &c, 20);
        assert_eq!(fired, vec![(20, Reminder::Exercise(0))]);
    }

    #[test]
    fn resume_ends_the_pause_and_restarts_timers() {
        let (mut s, c) = setup();
        s.pause();
        c.advance(25 * MIN);
        assert_eq!(s.tick(SEC, false), None);
        s.resume();
        assert!(!s.is_paused());
        assert_eq!(s.next_due(), Some((Kind::Exercise, 20 * MIN)));
    }

    #[test]
    fn working_hours_silence_outside_and_restart_at_the_start() {
        let mut cfg = Config::standard(N);
        cfg.working_hours = Some((9 * 60, 18 * 60));
        let (mut s, c) = setup_with(cfg);
        c.start_minute.set(8 * 60 + 30); // 08:30
        let fired = run(&mut s, &c, 30);
        assert!(fired.is_empty(), "nothing before 09:00: {fired:?}");
        // 09:00 restarted the timers.
        let fired = run(&mut s, &c, 20);
        assert_eq!(fired, vec![(20, Reminder::Exercise(0))]);
    }

    #[test]
    fn working_hours_end_stops_reminders() {
        let mut cfg = Config::standard(N);
        cfg.working_hours = Some((9 * 60, 18 * 60));
        let (mut s, c) = setup_with(cfg);
        c.start_minute.set(17 * 60 + 45);
        let fired = run(&mut s, &c, 60);
        assert!(fired.is_empty(), "{fired:?}");
    }

    #[test]
    fn full_screen_holds_a_due_reminder_until_it_ends() {
        let (mut s, c) = setup();
        c.advance(20 * MIN);
        assert_eq!(s.tick(SEC, true), None);
        c.advance(3 * MIN);
        assert_eq!(s.tick(SEC, true), None);
        c.advance(MIN);
        assert_eq!(s.tick(SEC, false), Some(Reminder::Exercise(0)));
    }

    #[test]
    fn rotation_skips_disabled_exercises() {
        let mut cfg = Config::standard(N);
        cfg.exercises_enabled = vec![false, true, false, true, false, false, false, false];
        let (mut s, _c) = setup_with(cfg);
        assert_eq!(s.exercise_now(), Some(Reminder::Exercise(1)));
        assert_eq!(s.exercise_now(), Some(Reminder::Exercise(3)));
        assert_eq!(s.exercise_now(), Some(Reminder::Exercise(1)));
    }

    #[test]
    fn no_exercises_enabled_means_stand_ups_only() {
        let mut cfg = Config::standard(N);
        cfg.exercises_enabled = vec![false; N];
        let (mut s, c) = setup_with(cfg);
        assert_eq!(s.exercise_now(), None);
        let fired = run(&mut s, &c, 60);
        assert_eq!(fired, vec![(30, Reminder::Stand), (60, Reminder::Stand)]);
    }

    #[test]
    fn exercise_now_restarts_the_exercise_timer() {
        let (mut s, c) = setup();
        c.advance(15 * MIN);
        assert_eq!(s.exercise_now(), Some(Reminder::Exercise(0)));
        assert_eq!(s.next_due(), Some((Kind::Stand, 15 * MIN)));
        let fired = run(&mut s, &c, 20);
        assert_eq!(fired, vec![(15, Reminder::Stand), (20, Reminder::Exercise(1))]);
    }

    #[test]
    fn next_due_reports_the_soonest() {
        let (mut s, c) = setup();
        assert_eq!(s.next_due(), Some((Kind::Exercise, 20 * MIN)));
        c.advance(20 * MIN);
        s.tick(SEC, false);
        assert_eq!(s.next_due(), Some((Kind::Stand, 10 * MIN)));
    }

    #[test]
    fn changing_intervals_restarts_timers() {
        let (mut s, c) = setup();
        c.advance(10 * MIN);
        let mut cfg = s.config().clone();
        cfg.stand_every = 45 * MIN;
        s.set_config(cfg);
        assert_eq!(s.next_due(), Some((Kind::Exercise, 20 * MIN)));
        let fired = run(&mut s, &c, 45);
        assert_eq!(fired, vec![(20, Reminder::Exercise(0)), (40, Reminder::Exercise(1)), (45, Reminder::Stand)]);
    }

    #[test]
    fn toggling_an_exercise_keeps_the_timers() {
        let (mut s, c) = setup();
        c.advance(10 * MIN);
        let mut cfg = s.config().clone();
        cfg.exercises_enabled[0] = false;
        s.set_config(cfg);
        assert_eq!(s.next_due(), Some((Kind::Exercise, 10 * MIN)));
        let fired = run(&mut s, &c, 10);
        assert_eq!(fired, vec![(10, Reminder::Exercise(1))]);
    }
}
