use clap::{Parser, ValueEnum};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum RenderMode {
    /// ANSI Markdown decoration over the terminal renderer (default)
    Markdown,
    /// Raw terminal renderer (no Markdown formatting)
    Plain,
}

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

    /// Whether the model may emit reasoning/thinking tokens (Qwen3, etc.)
    #[arg(long, env = "LLM_THINK", default_value_t = true, action = clap::ArgAction::Set, num_args = 1)]
    pub think: bool,

    /// Reply text rendering: `markdown` (ANSI) or `plain` (raw Markdown)
    #[arg(long, env = "LLM_RENDER", default_value = "markdown", value_enum)]
    pub render: RenderMode,

    /// Optional prompts to send before entering interactive mode
    #[arg()]
    pub prompts: Vec<String>,
}
