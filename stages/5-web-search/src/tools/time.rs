use serde::Deserialize;

use crate::datetime;

pub struct Time {
    pub timezone: String,
}

#[derive(Deserialize)]
pub(super) struct TimeArgs {
    pub timezone: Option<String>,
}

impl Time {
    pub fn definition() -> serde_json::Value {
        serde_json::json!({
            "type": "function",
            "function": {
                "name": "get_current_time",
                "description": "Get the current date and time in an IANA timezone (e.g. 'Asia/Kolkata', 'America/New_York'). Omit the timezone to use the configured default.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "timezone": { "type": "string", "description": "IANA timezone name, e.g. 'Asia/Kolkata'" }
                    },
                    "required": []
                }
            }
        })
    }

    pub fn call(&self, args: TimeArgs) -> Result<String, String> {
        let zone = args
            .timezone
            .as_deref()
            .filter(|z| !z.is_empty())
            .unwrap_or(&self.timezone);
        Ok(datetime::now_in_zone(zone))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn call_falls_back_to_configured_timezone() {
        let time = Time {
            timezone: "Asia/Kolkata".into(),
        };
        let out = time.call(TimeArgs { timezone: None }).unwrap();
        assert!(
            out.contains("+05:30") || out.contains("IST"),
            "expected Kolkata offset/abbrev, got {out}"
        );

        let out_empty = time
            .call(TimeArgs {
                timezone: Some("".into()),
            })
            .unwrap();
        assert!(
            out_empty.contains("+05:30") || out_empty.contains("IST"),
            "expected Kolkata offset/abbrev, got {out_empty}"
        );
    }
}
