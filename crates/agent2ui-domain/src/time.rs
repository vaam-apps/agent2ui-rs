//! A point in time, as the engine stamps an action with it.

use std::time::Duration;

/// A point in time, as the time since the Unix epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(pub Duration);

impl Timestamp {
    /// The timestamp `seconds` after the Unix epoch.
    #[must_use]
    pub const fn from_secs(seconds: u64) -> Self {
        Self(Duration::from_secs(seconds))
    }

    /// The timestamp as `YYYY-MM-DDThh:mm:ssZ` (ISO 8601, UTC, to the second), the form an A2UI
    /// `action` carries.
    ///
    /// The civil-from-days algorithm of Howard Hinnant, valid from 1970 on, where every quantity
    /// is unsigned.
    #[must_use]
    pub fn to_iso8601(self) -> String {
        let seconds = self.0.as_secs();
        let (days, in_day) = (seconds / 86_400, seconds % 86_400);
        let (hour, minute, second) = (in_day / 3_600, in_day % 3_600 / 60, in_day % 60);

        let shifted = days + 719_468;
        let era = shifted / 146_097;
        let day_of_era = shifted % 146_097;
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month_index = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * month_index + 2) / 5 + 1;
        let month = if month_index < 10 {
            month_index + 3
        } else {
            month_index - 9
        };
        let year = year_of_era + era * 400 + u64::from(month <= 2);

        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timestamp_is_iso_8601_utc() {
        assert_eq!(Timestamp::from_secs(0).to_iso8601(), "1970-01-01T00:00:00Z");
        assert_eq!(
            Timestamp::from_secs(951_782_400).to_iso8601(),
            "2000-02-29T00:00:00Z"
        );
        assert_eq!(
            Timestamp::from_secs(1_000_000_000).to_iso8601(),
            "2001-09-09T01:46:40Z"
        );
        assert_eq!(
            Timestamp::from_secs(1_800_000_000).to_iso8601(),
            "2027-01-15T08:00:00Z"
        );
    }
}
