use chrono::Local;
use chrono_tz::Tz;

/// Current time in the given IANA timezone (e.g. "Asia/Kolkata") formatted
/// with its weekday, offset and zone abbreviation, e.g.
/// "Friday 2026-12-25 05:30:16 +05:30 IST".
/// Falls back to the host's local time if the timezone name is unknown.
pub fn now_in_zone(zone: &str) -> String {
    match zone.parse::<Tz>() {
        Ok(tz) => {
            let now = chrono::Utc::now().with_timezone(&tz);
            now.format("%A %Y-%m-%d %H:%M:%S %:z %Z").to_string()
        }
        Err(_) => Local::now().format("%A %Y-%m-%d %H:%M:%S %:z").to_string(),
    }
}
