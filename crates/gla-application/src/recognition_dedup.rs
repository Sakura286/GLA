use std::time::{Duration, Instant};

pub struct RecognitionDeduplicator {
    short_window: Duration,
    last_presented: Option<(String, Instant)>,
}

impl RecognitionDeduplicator {
    pub const fn new(short_window: Duration) -> Self {
        Self {
            short_window,
            last_presented: None,
        }
    }

    pub fn should_present(&mut self, text: &str, now: Instant) -> bool {
        let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let is_recent_duplicate =
            self.last_presented
                .as_ref()
                .is_some_and(|(last, presented_at)| {
                    last == &normalized
                        && now.saturating_duration_since(*presented_at) <= self.short_window
                });
        if is_recent_duplicate {
            return false;
        }
        self.last_presented = Some((normalized, now));
        true
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::RecognitionDeduplicator;

    #[test]
    fn suppresses_equivalent_text_only_inside_the_short_window() {
        let started = Instant::now();
        let mut deduplicator = RecognitionDeduplicator::new(Duration::from_secs(5));

        assert!(deduplicator.should_present("  同じ\n台詞 ", started));
        assert!(!deduplicator.should_present("同じ 台詞", started + Duration::from_secs(2)));
        assert!(deduplicator.should_present("同じ 台詞", started + Duration::from_secs(6)));
        assert!(deduplicator.should_present("別の台詞", started + Duration::from_secs(7)));
    }
}
