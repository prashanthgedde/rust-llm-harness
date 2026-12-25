use clap::Parser;

#[derive(Parser, Debug)]
pub struct Config {
    #[arg(long, env = "LLM_BASE_URL", default_value = "http://localhost:11434/v1")]
    pub base_url: String,

    #[arg(long, env = "LLM_MODEL")]
    pub model: String,

    #[arg(long, env = "LLM_API_KEY")]
    pub api_key: Option<String>,

    /// IANA timezone used as the default for get_current_time (e.g. Asia/Kolkata)
    #[arg(long, env = "LLM_TIMEZONE", default_value = "Asia/Kolkata")]
    pub timezone: String,

    /// Optional prompts to send before entering interactive mode
    #[arg()]
    pub prompts: Vec<String>,
}
