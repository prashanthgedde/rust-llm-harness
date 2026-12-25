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
