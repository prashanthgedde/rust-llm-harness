use clap::Parser;

/// Configuration parsed from command-line flags or environment variables.
#[derive(Parser, Debug)]
pub struct Config {
    #[arg(long, env = "LLM_BASE_URL", default_value = "http://localhost:11434/v1")]
    pub base_url: String,

    #[arg(long, env = "LLM_MODEL")]
    pub model: String,

    #[arg(long, env = "LLM_API_KEY")]
    pub api_key: Option<String>,

    /// The prompt to send to the LLM
    pub prompt: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn config_parses_explicit_cli_flags() {
        let config = Config::try_parse_from([
            "stage1-single-request",
            "--base-url",
            "https://openrouter.ai/api/v1",
            "--model",
            "openai/gpt-4o-mini",
            "--api-key",
            "sk-test",
            "What is Rust?",
        ])
        .expect("parse should succeed");

        assert_eq!(config.base_url, "https://openrouter.ai/api/v1");
        assert_eq!(config.model, "openai/gpt-4o-mini");
        assert_eq!(config.api_key.as_deref(), Some("sk-test"));
        assert_eq!(config.prompt, "What is Rust?");
    }

    #[test]
    fn base_url_default_is_local_ollama_v1() {
        let cmd = Config::command();
        let base_url = cmd
            .get_arguments()
            .find(|arg| arg.get_long() == Some("base-url"))
            .expect("base-url argument");

        assert_eq!(
            base_url.get_default_values(),
            &["http://localhost:11434/v1"]
        );
    }

    #[test]
    fn model_arg_is_required() {
        let cmd = Config::command();
        let model = cmd
            .get_arguments()
            .find(|arg| arg.get_long() == Some("model"))
            .expect("model argument");

        assert!(model.is_required_set());
    }
}
