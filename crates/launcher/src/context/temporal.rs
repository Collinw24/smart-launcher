//! Temporal pattern detection for smart search.
//!
//! Analyzes time-based patterns to predict what users need based on:
//! - Time of day (morning routines, end-of-day tasks)
//! - Day of week (weekly patterns)
//! - Day of month (monthly tasks)

use chrono::{Datelike, Local, Timelike, Weekday};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemporalContext {
    pub hour: u32,
    pub day_of_week: Weekday,
    pub day_of_month: u32,
    pub month: u32,
}

impl Default for TemporalContext {
    fn default() -> Self {
        Self::now()
    }
}

impl TemporalContext {
    pub fn now() -> Self {
        let now = Local::now();
        Self {
            hour: now.hour(),
            day_of_week: now.weekday(),
            day_of_month: now.day(),
            month: now.month(),
        }
    }

    pub fn time_of_day(&self) -> TimeOfDay {
        match self.hour {
            0..=6 => TimeOfDay::EarlyMorning,
            7..=11 => TimeOfDay::Morning,
            12..=13 => TimeOfDay::Midday,
            14..=17 => TimeOfDay::Afternoon,
            18..=21 => TimeOfDay::Evening,
            _ => TimeOfDay::Night,
        }
    }

    pub fn is_weekend(&self) -> bool {
        matches!(self.day_of_week, Weekday::Sat | Weekday::Sun)
    }

    pub fn is_end_of_month(&self) -> bool {
        self.day_of_month >= 25
    }

    pub fn is_first_of_month(&self) -> bool {
        self.day_of_month <= 5
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeOfDay {
    EarlyMorning,
    Morning,
    Midday,
    Afternoon,
    Evening,
    Night,
}

#[derive(Debug, Clone)]
pub struct TemporalBoosts {
    pub entity_boosts: Vec<(String, f64, String)>,
    pub action_boosts: Vec<(String, f64, String)>,
    pub hints: Vec<String>,
}

impl Default for TemporalBoosts {
    fn default() -> Self {
        Self {
            entity_boosts: vec![],
            action_boosts: vec![],
            hints: vec![],
        }
    }
}

pub fn get_temporal_boosts(ctx: &TemporalContext, user_role: Option<&str>) -> TemporalBoosts {
    let mut boosts = TemporalBoosts::default();

    match ctx.time_of_day() {
        TimeOfDay::Morning => {
            if user_role == Some("admin") {
                boosts.entity_boosts.push((
                    "order".to_string(),
                    0.15,
                    "Morning is often order review time".to_string(),
                ));
                boosts
                    .hints
                    .push("Good time for reviewing pending orders".to_string());
            }
            boosts.action_boosts.push((
                "review".to_string(),
                0.1,
                "Morning review tasks".to_string(),
            ));
        }
        TimeOfDay::Afternoon => {
            boosts.entity_boosts.push((
                "person".to_string(),
                0.1,
                "Customer interactions peak afternoon".to_string(),
            ));
        }
        TimeOfDay::Evening => {
            boosts.action_boosts.push((
                "report".to_string(),
                0.15,
                "End of day reporting".to_string(),
            ));
        }
        _ => {}
    }

    if ctx.day_of_week == Weekday::Fri {
        boosts.entity_boosts.push((
            "order".to_string(),
            0.1,
            "Friday order processing".to_string(),
        ));
        boosts
            .hints
            .push("Friday: Good time to process pending orders".to_string());
    }

    if ctx.is_first_of_month() {
        boosts.entity_boosts.push((
            "document".to_string(),
            0.15,
            "Start of month reporting".to_string(),
        ));
        boosts
            .hints
            .push("Start of month: Time for monthly reports".to_string());
    }

    if ctx.is_end_of_month() {
        boosts.entity_boosts.push((
            "order".to_string(),
            0.1,
            "End of month order closing".to_string(),
        ));
        boosts
            .hints
            .push("End of month: Review outstanding orders".to_string());
    }

    boosts
}

pub fn get_temporal_entity_boost(
    entity_type: &str,
    ctx: &TemporalContext,
    user_role: Option<&str>,
) -> f64 {
    let boosts = get_temporal_boosts(ctx, user_role);
    boosts
        .entity_boosts
        .iter()
        .filter(|(et, _, _)| et == entity_type)
        .map(|(_, boost, _)| boost)
        .sum()
}

pub fn get_temporal_context_hints(ctx: &TemporalContext, user_role: Option<&str>) -> Vec<String> {
    get_temporal_boosts(ctx, user_role).hints
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_time_of_day() {
        let morning = TemporalContext {
            hour: 9,
            day_of_week: Weekday::Mon,
            day_of_month: 15,
            month: 6,
        };
        assert_eq!(morning.time_of_day(), TimeOfDay::Morning);

        let evening = TemporalContext {
            hour: 19,
            day_of_week: Weekday::Mon,
            day_of_month: 15,
            month: 6,
        };
        assert_eq!(evening.time_of_day(), TimeOfDay::Evening);
    }

    #[test]
    fn test_end_of_month() {
        let eom = TemporalContext {
            hour: 12,
            day_of_week: Weekday::Tue,
            day_of_month: 28,
            month: 6,
        };
        assert!(eom.is_end_of_month());

        let mid = TemporalContext {
            hour: 12,
            day_of_week: Weekday::Tue,
            day_of_month: 15,
            month: 6,
        };
        assert!(!mid.is_end_of_month());
    }

    #[test]
    fn test_first_of_month_boosts() {
        let ctx = TemporalContext {
            hour: 12,
            day_of_week: Weekday::Mon,
            day_of_month: 2,
            month: 6,
        };
        let boosts = get_temporal_boosts(&ctx, None);

        assert!(boosts
            .entity_boosts
            .iter()
            .any(|(et, _, _)| et == "document"));
        assert!(!boosts.hints.is_empty());
    }
}
