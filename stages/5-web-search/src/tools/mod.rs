mod fetch_url;
mod tavily;
mod time;
mod web_search;

use crate::config::Endpoint;
use fetch_url::FetchUrl;
use tavily::Tavily;
use time::Time;
use web_search::WebSearch;

/// Tool definitions + dispatch. `search`/`fetch` are set only when an API key is configured.
pub struct Tools {
    time: Time,
    search: Option<WebSearch>,
    fetch: Option<FetchUrl>,
}

fn parse<T: serde::de::DeserializeOwned>(args: &str) -> Result<T, String> {
    let args = if args.trim().is_empty() { "{}" } else { args };
    serde_json::from_str(args).map_err(|e| format!("invalid arguments: {e}"))
}

impl Tools {
    pub fn new(client: reqwest::Client, timezone: String, search: &Endpoint) -> Self {
        let tavily = Tavily::from_endpoint(client, search);
        Self {
            time: Time { timezone },
            search: tavily.clone().map(WebSearch::new),
            fetch: tavily.map(FetchUrl::new),
        }
    }

    /// OpenAI-format tool list. Includes Tavily tools only when search is configured.
    pub fn definitions(&self) -> serde_json::Value {
        let mut tools = vec![Time::definition()];
        if self.search.is_some() {
            tools.push(WebSearch::definition());
        }
        if self.fetch.is_some() {
            tools.push(FetchUrl::definition());
        }
        serde_json::Value::Array(tools)
    }

    /// Execute a tool by name with its JSON arguments, returning the result text.
    pub async fn dispatch(&self, name: &str, arguments: &str) -> Result<String, String> {
        match (name, &self.search, &self.fetch) {
            ("get_current_time", _, _) => self.time.call(parse(arguments)?),
            ("web_search", Some(search), _) => search.call(parse(arguments)?).await,
            ("fetch_url", _, Some(fetch)) => fetch.call(parse(arguments)?).await,
            (other, _, _) => Err(format!("unknown tool: {other}")),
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
    fn definitions_omit_tavily_tools_when_unconfigured() {
        assert_eq!(
            tool_names(&tools_with_search(None, None)),
            ["get_current_time"]
        );
    }

    #[test]
    fn definitions_include_web_search_and_fetch_url_when_configured() {
        assert_eq!(
            tool_names(&tools_with_search(None, Some("tvly-test"))),
            ["get_current_time", "web_search", "fetch_url"]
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
