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
    /// Exercises still to show this round, shuffled; the next one is at the end.
    round: Vec<usize>,
    /// The exercise shown last, so a new round never starts with it.
    last_exercise: Option<usize>,
    /// State of the small random generator that shuffles each round.
    rng: u64,
    /// A snoozed exercise comes back as itself, not as the next in rotation.
    repeat_exercise: Option<usize>,
    paused_until: Option<Duration>,
    /// The user has been idle past `idle_reset`; timers restart when they return.
    away: bool,
    /// Outside working hours; timers restart when the hours begin.
    off_hours: bool,
}

impl<C: Clock> Scheduler<C> {
    /// `seed` drives the exercise shuffle: pass a random one in the app, a fixed one in tests.
    pub fn new(cfg: Config, clock: C, seed: u64) -> Self {
        let now = clock.now();
        let mut s = Scheduler {
            clock,
            cfg,
            next_stand: now,
            next_exercise: now,
            round: Vec::new(),
            last_exercise: None,
            rng: seed,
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

    /// The next exercise in a shuffled rotation: every enabled exercise shows once
    /// per round, each round in a fresh random order, never the same one twice in a row.
    fn take_exercise(&mut self) -> Option<Reminder> {
        if let Some(i) = self.repeat_exercise.take() {
            self.last_exercise = Some(i);
            return Some(Reminder::Exercise(i));
        }
        let enabled = &self.cfg.exercises_enabled;
        self.round.retain(|&i| enabled.get(i).copied().unwrap_or(false));
        if self.round.is_empty() {
            self.new_round();
        }
        let i = self.round.pop()?;
        self.last_exercise = Some(i);
        Some(Reminder::Exercise(i))
    }

    fn new_round(&mut self) {
        let mut round: Vec<usize> = (0..self.cfg.exercises_enabled.len()).filter(|&i| self.enabled(i)).collect();
        // Fisher-Yates.
        for k in (1..round.len()).rev() {
            let j = (self.next_random() % (k as u64 + 1)) as usize;
            round.swap(k, j);
        }
        // The round is taken from the end: don't open it with the one just shown.
        let n = round.len();
        if n > 1 && Some(round[n - 1]) == self.last_exercise {
            let j = (self.next_random() % (n as u64 - 1)) as usize;
            round.swap(n - 1, j);
        }
        self.round = round;
    }

    /// splitmix64: tiny and good enough for shuffling a handful of exercises.
    fn next_random(&mut self) -> u64 {
        self.rng = self.rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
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
    const SEED: u64 = 7;
    const S: Kind = Kind::Stand;
    const E: Kind = Kind::Exercise;

    fn kind(r: Reminder) -> Kind {
        match r {
            Reminder::Stand => Kind::Stand,
            Reminder::Exercise(_) => Kind::Exercise,
        }
    }

    /// When each reminder fired and what kind it was, ignoring which exercise.
    fn kinds(fired: &[(u32, Reminder)]) -> Vec<(u32, Kind)> {
        fired.iter().map(|&(m, r)| (m, kind(r))).collect()
    }

    fn picks(s: &mut Scheduler<FakeClock>, n: usize) -> Vec<usize> {
        (0..n)
            .map(|_| match s.exercise_now() {
                Some(Reminder::Exercise(i)) => i,
                other => panic!("expected an exercise, got {other:?}"),
            })
            .collect()
    }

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
        (Scheduler::new(cfg, clock.clone(), SEED), clock)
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
        assert_eq!(kinds(&fired), vec![(20, E), (30, S), (40, E)]);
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
        assert_eq!(&kinds(&fired)[3..], &[(60, S), (65, E)]);
    }

    #[test]
    fn exercise_due_just_before_a_stand_up_counts_as_together() {
        let mut cfg = Config::standard(N);
        cfg.exercise_every = 29 * MIN;
        let (mut s, c) = setup_with(cfg);
        let fired = run(&mut s, &c, 36);
        assert_eq!(kinds(&fired), vec![(29, S), (34, E)]);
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
        assert_eq!(s.tick(SEC, false).map(kind), Some(E));
    }

    #[test]
    fn idle_under_5_min_changes_nothing() {
        let (mut s, c) = setup();
        c.advance(20 * MIN);
        assert_eq!(s.tick(4 * MIN, false).map(kind), Some(E));
    }

    #[test]
    fn snooze_brings_the_same_reminder_back_after_10_min() {
        let (mut s, c) = setup();
        let fired = run(&mut s, &c, 20);
        assert_eq!(kinds(&fired), vec![(20, E)]);
        let snoozed = fired[0].1;
        s.snooze(snoozed);
        let fired = run(&mut s, &c, 10);
        // Minute 30: stand and the snoozed exercise collide; stand first.
        assert_eq!(fired, vec![(10, Reminder::Stand)]);
        let fired = run(&mut s, &c, 5);
        assert_eq!(fired, vec![(5, snoozed)]);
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
        assert_eq!(s.tick(SEC, false).map(kind), Some(E));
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
        assert_eq!(kinds(&fired), vec![(20, E)]);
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
        assert_eq!(kinds(&fired), vec![(20, E)]);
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
        assert_eq!(s.tick(SEC, false).map(kind), Some(E));
    }

    #[test]
    fn rotation_skips_disabled_exercises() {
        let mut cfg = Config::standard(N);
        cfg.exercises_enabled = vec![false, true, false, true, false, false, false, false];
        let (mut s, _c) = setup_with(cfg);
        let p = picks(&mut s, 20);
        // Only 1 and 3, and never twice in a row, so they alternate.
        assert!(p.iter().all(|&i| i == 1 || i == 3), "{p:?}");
        assert!(p.windows(2).all(|w| w[0] != w[1]), "{p:?}");
    }

    #[test]
    fn every_exercise_shows_once_per_round_in_a_new_order() {
        let (mut s, _c) = setup();
        let rounds: Vec<Vec<usize>> = (0..6).map(|_| picks(&mut s, N)).collect();
        for r in &rounds {
            let mut sorted = r.clone();
            sorted.sort();
            assert_eq!(sorted, (0..N).collect::<Vec<_>>(), "round {r:?}");
        }
        assert!(rounds.windows(2).any(|w| w[0] != w[1]), "every round the same: {rounds:?}");
        assert!(rounds.iter().any(|r| *r != (0..N).collect::<Vec<_>>()), "{rounds:?}");
    }

    #[test]
    fn never_the_same_exercise_twice_in_a_row() {
        for seed in 0..300 {
            let mut s = Scheduler::new(Config::standard(N), FakeClock::default(), seed);
            let p = picks(&mut s, 5 * N);
            assert!(p.windows(2).all(|w| w[0] != w[1]), "seed {seed}: {p:?}");
        }
    }

    #[test]
    fn different_seeds_give_different_orders() {
        let firsts: Vec<Vec<usize>> = (0..10)
            .map(|seed| picks(&mut Scheduler::new(Config::standard(N), FakeClock::default(), seed), N))
            .collect();
        assert!(firsts.windows(2).any(|w| w[0] != w[1]), "{firsts:?}");
    }

    #[test]
    fn a_switched_off_exercise_drops_out_of_the_current_round() {
        let (mut s, _c) = setup();
        let first = picks(&mut s, 2);
        let mut cfg = s.config().clone();
        let off = (0..N).find(|i| !first.contains(i)).unwrap();
        cfg.exercises_enabled[off] = false;
        s.set_config(cfg);
        let rest = picks(&mut s, 3 * N);
        assert!(!rest.contains(&off), "{rest:?}");
        let mut round: Vec<usize> = first.iter().chain(&rest[..N - 3]).copied().collect();
        round.sort();
        assert_eq!(round, (0..N).filter(|&i| i != off).collect::<Vec<_>>());
    }

    #[test]
    fn one_exercise_on_just_repeats() {
        let mut cfg = Config::standard(N);
        cfg.exercises_enabled = vec![false; N];
        cfg.exercises_enabled[4] = true;
        let (mut s, _c) = setup_with(cfg);
        assert_eq!(picks(&mut s, 3), vec![4, 4, 4]);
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
        assert_eq!(s.exercise_now().map(kind), Some(E));
        assert_eq!(s.next_due(), Some((Kind::Stand, 15 * MIN)));
        let fired = run(&mut s, &c, 20);
        assert_eq!(kinds(&fired), vec![(15, S), (20, E)]);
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
        assert_eq!(kinds(&fired), vec![(20, E), (40, E), (45, S)]);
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
        assert_eq!(kinds(&fired), vec![(10, E)]);
        assert_ne!(fired[0].1, Reminder::Exercise(0));
    }
}
