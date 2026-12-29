mod time;
mod web_search;

use crate::config::Endpoint;
use time::Time;
use web_search::WebSearch;

/// Tool definitions + dispatch. `search` is set only when an API key is configured.
pub struct Tools {
    time: Time,
    search: Option<WebSearch>,
}

fn parse<T: serde::de::DeserializeOwned>(args: &str) -> Result<T, String> {
    let args = if args.trim().is_empty() { "{}" } else { args };
    serde_json::from_str(args).map_err(|e| format!("invalid arguments: {e}"))
}

impl Tools {
    pub fn new(client: reqwest::Client, timezone: String, search: &Endpoint) -> Self {
        Self {
            time: Time { timezone },
            search: WebSearch::from_endpoint(client, search),
        }
    }

    /// OpenAI-format tool list. Includes `web_search` only when search is configured.
    pub fn definitions(&self) -> serde_json::Value {
        let mut tools = vec![Time::definition()];
        if self.search.is_some() {
            tools.push(WebSearch::definition());
        }
        serde_json::Value::Array(tools)
    }

    /// Execute a tool by name with its JSON arguments, returning the result text.
    pub async fn dispatch(&self, name: &str, arguments: &str) -> Result<String, String> {
        match (name, &self.search) {
            ("get_current_time", _) => self.time.call(parse(arguments)?),
            ("web_search", Some(search)) => search.call(parse(arguments)?).await,
            (other, _) => Err(format!("unknown tool: {other}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools_with_search(base_url: Option<String>, api_key: Option<&str>) -> Tools {
        Tools::new(
            reqwest::Client::new(),
            "UTC".into(),
            &Endpoint {
                base_url,
                api_key: api_key.map(str::to_string),
                model: None,
            },
        )
    }

    fn tool_names(tools: &Tools) -> Vec<String> {
        tools
            .definitions()
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["function"]["name"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn definitions_omit_web_search_when_unconfigured() {
        assert_eq!(
            tool_names(&tools_with_search(None, None)),
            ["get_current_time"]
        );
    }

    #[test]
    fn definitions_include_web_search_when_configured() {
        assert_eq!(
            tool_names(&tools_with_search(None, Some("tvly-test"))),
            ["get_current_time", "web_search"]
        );
    }

    #[test]
    fn parse_blank_as_empty_object_and_missing_field_errors() {
        #[derive(serde::Deserialize)]
        struct Empty {}
        assert!(parse::<Empty>("").is_ok());
        assert!(parse::<Empty>("  \n").is_ok());

        let err = match parse::<web_search::SearchArgs>("{}") {
            Ok(_) => panic!("expected missing query to fail"),
            Err(e) => e,
        };
        assert!(err.starts_with("invalid arguments"), "{err}");
    }
}
