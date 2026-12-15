//! User settings, stored as JSON in `%APPDATA%\HealthPopup\settings.json`.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub stand_minutes: u32,
    pub exercise_minutes: u32,
    pub popup_seconds: u32,
    pub working_hours_only: bool,
    /// Minutes after midnight.
    pub work_start: u32,
    pub work_end: u32,
    pub quiet_in_full_screen: bool,
    pub start_with_windows: bool,
    /// Ids from assets/exercises.json that the user switched off.
    pub disabled_exercises: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            stand_minutes: 30,
            exercise_minutes: 20,
            popup_seconds: 10,
            working_hours_only: false,
            work_start: 9 * 60,
            work_end: 18 * 60,
            quiet_in_full_screen: true,
            start_with_windows: true,
            disabled_exercises: Vec::new(),
        }
    }
}

pub const STAND_RANGE: (u32, u32, u32) = (10, 120, 5); // min, max, step (minutes)
pub const EXERCISE_RANGE: (u32, u32, u32) = (10, 120, 5);
pub const POPUP_RANGE: (u32, u32, u32) = (5, 60, 5); // seconds
pub const HOURS_STEP: u32 = 30; // minutes

impl Settings {
    pub fn path() -> Option<PathBuf> {
        let appdata = std::env::var_os("APPDATA")?;
        Some(PathBuf::from(appdata).join("HealthPopup").join("settings.json"))
    }

    /// Load settings, falling back to defaults when the file is missing or unreadable.
    pub fn load() -> Self {
        Self::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|s| Self::from_json(&s))
            .unwrap_or_default()
    }

    pub fn from_json(s: &str) -> Self {
        serde_json::from_str::<Settings>(s).map(Settings::clamped).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path().ok_or_else(|| std::io::Error::other("APPDATA is not set"))?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(tmp, path)
    }

    /// Keep values inside the ranges the settings window offers.
    pub fn clamped(mut self) -> Self {
        let clamp = |v: u32, (lo, hi, _): (u32, u32, u32)| v.clamp(lo, hi);
        self.stand_minutes = clamp(self.stand_minutes, STAND_RANGE);
        self.exercise_minutes = clamp(self.exercise_minutes, EXERCISE_RANGE);
        self.popup_seconds = clamp(self.popup_seconds, POPUP_RANGE);
        self.work_start = self.work_start.min(24 * 60 - HOURS_STEP);
        self.work_end = self.work_end.min(24 * 60 - HOURS_STEP);
        self
    }

    pub fn exercise_enabled(&self, id: &str) -> bool {
        !self.disabled_exercises.iter().any(|d| d == id)
    }

    pub fn set_exercise_enabled(&mut self, id: &str, on: bool) {
        self.disabled_exercises.retain(|d| d != id);
        if !on {
            self.disabled_exercises.push(id.to_string());
        }
    }
}

/// "09:00" from minutes after midnight.
pub fn hhmm(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60 % 24, minutes % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_json() {
        let mut s = Settings::default();
        s.stand_minutes = 45;
        s.set_exercise_enabled("hip-flexor", false);
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(Settings::from_json(&json), s);
    }

    #[test]
    fn missing_fields_take_defaults() {
        let s = Settings::from_json(r#"{ "stand_minutes": 40 }"#);
        assert_eq!(s.stand_minutes, 40);
        assert_eq!(s.exercise_minutes, 20);
        assert!(s.quiet_in_full_screen);
    }

    #[test]
    fn garbage_gives_defaults_and_out_of_range_is_clamped() {
        assert_eq!(Settings::from_json("not json"), Settings::default());
        let s = Settings::from_json(r#"{ "stand_minutes": 1, "popup_seconds": 999 }"#);
        assert_eq!((s.stand_minutes, s.popup_seconds), (10, 60));
    }

    #[test]
    fn toggling_an_exercise() {
        let mut s = Settings::default();
        assert!(s.exercise_enabled("chin-tuck"));
        s.set_exercise_enabled("chin-tuck", false);
        s.set_exercise_enabled("chin-tuck", false);
        assert_eq!(s.disabled_exercises, vec!["chin-tuck".to_string()]);
        s.set_exercise_enabled("chin-tuck", true);
        assert!(s.exercise_enabled("chin-tuck"));
    }

    #[test]
    fn formats_times() {
        assert_eq!(hhmm(9 * 60), "09:00");
        assert_eq!(hhmm(18 * 60 + 30), "18:30");
    }
}
