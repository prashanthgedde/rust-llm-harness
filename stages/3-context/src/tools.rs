use crate::datetime;

/// The list of tools exposed to the model, in the OpenAI "tools" format.
pub fn definitions() -> serde_json::Value {
    serde_json::json!([
        {
            "type": "function",
            "function": {
                "name": "get_current_time",
                "description": "Get the current date and time in an IANA timezone (e.g. 'Asia/Kolkata', 'America/New_York'). Omit the timezone to use the configured default.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "timezone": {
                            "type": "string",
                            "description": "IANA timezone name, e.g. 'Asia/Kolkata'"
                        }
                    },
                    "required": []
                }
            }
        }
    ])
}

/// Execute a tool by name with its JSON arguments, returning the result text.
pub fn dispatch(name: &str, arguments: &str, default_timezone: &str) -> Result<String, String> {
    match name {
        "get_current_time" => {
            let args: serde_json::Value =
                serde_json::from_str(arguments).map_err(|e| format!("invalid arguments: {e}"))?;

            let zone = args["timezone"]
                .as_str()
                .filter(|z| !z.is_empty())
                .unwrap_or(default_timezone);

            Ok(datetime::now_in_zone(zone))
        }
        other => Err(format!("unknown tool: {other}")),
    }
}
