use beacon_core::AccountUsage;

const WARNING_PERCENT: f64 = 80.0;
const CRITICAL_PERCENT: f64 = 95.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UsageLevel {
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Crossing {
    pub window: &'static str,
    pub percent: f64,
    pub level: UsageLevel,
}

impl Crossing {
    pub fn title(&self) -> String {
        format!("{} usage at {}%", self.window, self.percent.round())
    }

    pub fn body(&self) -> &'static str {
        match self.level {
            UsageLevel::Warning => "Approaching the limit",
            UsageLevel::Critical => "Almost at the limit",
        }
    }
}

pub fn level(percent: f64) -> Option<UsageLevel> {
    if percent >= CRITICAL_PERCENT {
        Some(UsageLevel::Critical)
    } else if percent >= WARNING_PERCENT {
        Some(UsageLevel::Warning)
    } else {
        None
    }
}

fn windows(usage: &AccountUsage) -> [(&'static str, Option<f64>); 2] {
    [
        ("5-hour", usage.five_hour_percent),
        ("7-day", usage.seven_day_percent),
    ]
}

pub fn tint(usage: Option<&AccountUsage>) -> Option<UsageLevel> {
    usage?
        .five_hour_percent
        .into_iter()
        .chain(usage?.seven_day_percent)
        .filter_map(level)
        .max()
}

#[derive(Debug, Default)]
pub struct UsageWatch {
    notified: Option<[Option<UsageLevel>; 2]>,
}

impl UsageWatch {
    pub fn observe(&mut self, usage: Option<&AccountUsage>) -> Vec<Crossing> {
        let Some(usage) = usage else {
            return Vec::new();
        };
        let current = windows(usage);
        let Some(notified) = &mut self.notified else {
            self.notified = Some(current.map(|(_, percent)| percent.and_then(level)));
            return Vec::new();
        };
        let mut crossings = Vec::new();
        for ((window, percent), notified) in current.into_iter().zip(notified.iter_mut()) {
            let now = percent.and_then(level);
            if now > *notified
                && let (Some(percent), Some(level)) = (percent, now)
            {
                crossings.push(Crossing {
                    window,
                    percent,
                    level,
                });
            }
            if percent.is_some() {
                *notified = now;
            }
        }
        crossings
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use beacon_core::UsageSource;

    fn usage(five_hour: Option<f64>, seven_day: Option<f64>) -> AccountUsage {
        AccountUsage {
            five_hour_percent: five_hour,
            five_hour_resets_at: None,
            seven_day_percent: seven_day,
            seven_day_resets_at: None,
            fetched_ms: None,
            source: UsageSource::Probe,
        }
    }

    fn levels(
        watch: &mut UsageWatch,
        five_hour: f64,
        seven_day: f64,
    ) -> Vec<(&'static str, UsageLevel)> {
        watch
            .observe(Some(&usage(Some(five_hour), Some(seven_day))))
            .into_iter()
            .map(|crossing| (crossing.window, crossing.level))
            .collect()
    }

    #[test]
    fn the_levels_start_at_eighty_and_ninety_five_percent() {
        assert_eq!(level(79.9), None);
        assert_eq!(level(80.0), Some(UsageLevel::Warning));
        assert_eq!(level(94.9), Some(UsageLevel::Warning));
        assert_eq!(level(95.0), Some(UsageLevel::Critical));
        assert_eq!(level(100.0), Some(UsageLevel::Critical));
    }

    #[test]
    fn the_tint_follows_the_worse_window() {
        assert_eq!(tint(None), None);
        assert_eq!(tint(Some(&usage(Some(10.0), Some(79.0)))), None);
        assert_eq!(
            tint(Some(&usage(Some(10.0), Some(81.0)))),
            Some(UsageLevel::Warning)
        );
        assert_eq!(
            tint(Some(&usage(Some(96.0), Some(81.0)))),
            Some(UsageLevel::Critical)
        );
        assert_eq!(tint(Some(&usage(None, None))), None);
    }

    #[test]
    fn the_first_reading_is_a_baseline_even_when_it_is_already_high() {
        let mut watch = UsageWatch::default();
        assert!(levels(&mut watch, 85.0, 20.0).is_empty());
        assert!(levels(&mut watch, 86.0, 20.0).is_empty());
    }

    #[test]
    fn each_level_is_announced_once_per_window() {
        let mut watch = UsageWatch::default();
        assert!(levels(&mut watch, 10.0, 10.0).is_empty());
        assert_eq!(
            levels(&mut watch, 80.0, 10.0),
            [("5-hour", UsageLevel::Warning)]
        );
        assert!(levels(&mut watch, 90.0, 10.0).is_empty());
        assert_eq!(
            levels(&mut watch, 95.0, 10.0),
            [("5-hour", UsageLevel::Critical)]
        );
        assert!(levels(&mut watch, 99.0, 10.0).is_empty());
        assert_eq!(
            levels(&mut watch, 99.0, 96.0),
            [("7-day", UsageLevel::Critical)]
        );
    }

    #[test]
    fn jumping_straight_past_both_levels_announces_only_the_higher() {
        let mut watch = UsageWatch::default();
        levels(&mut watch, 10.0, 10.0);
        assert_eq!(
            levels(&mut watch, 97.0, 10.0),
            [("5-hour", UsageLevel::Critical)]
        );
    }

    #[test]
    fn a_window_reset_re_arms_both_levels() {
        let mut watch = UsageWatch::default();
        levels(&mut watch, 10.0, 10.0);
        levels(&mut watch, 96.0, 10.0);
        assert!(levels(&mut watch, 2.0, 10.0).is_empty());
        assert_eq!(
            levels(&mut watch, 81.0, 10.0),
            [("5-hour", UsageLevel::Warning)]
        );
    }

    #[test]
    fn a_missing_window_keeps_what_was_already_announced() {
        let mut watch = UsageWatch::default();
        levels(&mut watch, 10.0, 10.0);
        levels(&mut watch, 85.0, 10.0);
        assert!(watch.observe(Some(&usage(None, Some(10.0)))).is_empty());
        assert!(levels(&mut watch, 86.0, 10.0).is_empty());
        assert!(watch.observe(None).is_empty());
    }

    #[test]
    fn the_toast_names_the_window_and_the_rounded_percentage() {
        let crossing = Crossing {
            window: "5-hour",
            percent: 94.6,
            level: UsageLevel::Warning,
        };
        assert_eq!(crossing.title(), "5-hour usage at 95%");
        assert_eq!(crossing.body(), "Approaching the limit");
    }
}
