use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aix_tools::render::format_time;

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

pub fn utc(millis: i64) -> String {
    format_time(UNIX_EPOCH + Duration::from_millis(millis.max(0) as u64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_the_epoch() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
    }

    #[test]
    fn formats_known_instants_at_second_precision() {
        assert_eq!(utc(1_796_748_000_000), "2026-12-08T16:40:00Z");
        assert_eq!(utc(1_796_568_836_911), "2026-12-06T14:53:56Z");
        assert_eq!(utc(-1), "1970-01-01T00:00:00Z");
    }

    #[test]
    fn now_is_after_2020() {
        assert!(now_ms() > 1_577_836_800_000);
    }
}
