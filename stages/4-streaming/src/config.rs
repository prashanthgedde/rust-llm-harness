use std::path::{Path, PathBuf};

use clap::{Parser, ValueEnum};
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RenderMode {
    /// ANSI Markdown decoration over the terminal renderer (default)
    Markdown,
    /// Raw terminal renderer (no Markdown formatting)
    Plain,
}

/// Shared `[llm]` / `[search]` shape (`model` is only for llm).
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct Endpoint {
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub model: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct FileConfig {
    timezone: Option<String>,
    think: Option<bool>,
    render: Option<RenderMode>,
    llm: Option<Endpoint>,
    search: Option<Endpoint>,
}

#[derive(Parser, Debug)]
pub struct Args {
    /// TOML config path (default: `$HOME/.config/rust-harness/config.toml`)
    #[arg(long, env = "LLM_CONFIG")]
    pub config: Option<PathBuf>,
    #[arg(long, env = "LLM_BASE_URL")]
    pub base_url: Option<String>,
    #[arg(long, env = "LLM_MODEL")]
    pub model: Option<String>,
    #[arg(long, env = "LLM_API_KEY")]
    pub api_key: Option<String>,
    /// IANA timezone used as the default for get_current_time (e.g. Asia/Kolkata)
    #[arg(long, env = "LLM_TIMEZONE")]
    pub timezone: Option<String>,
    /// Whether the model may emit reasoning/thinking tokens (Qwen3, etc.)
    #[arg(long, env = "LLM_THINK", action = clap::ArgAction::Set, num_args = 1)]
    pub think: Option<bool>,
    /// Reply text rendering: `markdown` (ANSI) or `plain` (raw Markdown)
    #[arg(long, env = "LLM_RENDER", value_enum)]
    pub render: Option<RenderMode>,
    /// Optional prompts to send before entering interactive mode
    #[arg()]
    pub prompts: Vec<String>,
}

/// Resolved settings: CLI flag > env > file > built-in default.
#[derive(Debug, Clone)]
pub struct Config {
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
    pub timezone: String,
    pub think: bool,
    pub render: RenderMode,
    #[allow(dead_code)] // reserved for a later web_search tool
    pub search: Endpoint,
    pub prompts: Vec<String>,
}

impl Args {
    pub fn resolve(self) -> Result<Config, String> {
        let file = load_file(self.config.as_deref())?;
        merge(self, file)
    }
}

fn parse_toml(text: &str) -> Result<FileConfig, String> {
    toml::from_str(text).map_err(|e| e.to_string())
}

fn load_file(explicit: Option<&Path>) -> Result<FileConfig, String> {
    let path = match explicit {
        Some(p) => p.to_path_buf(),
        None => {
            let Some(home) = std::env::home_dir() else {
                return Ok(FileConfig::default());
            };
            let path = home.join(".config/rust-harness/config.toml");
            if !path.exists() {
                return Ok(FileConfig::default());
            }
            path
        }
    };
    let text =
        std::fs::read_to_string(&path).map_err(|e| format!("config {}: {e}", path.display()))?;
    parse_toml(&text).map_err(|e| format!("config {}: {e}", path.display()))
}

fn merge(args: Args, file: FileConfig) -> Result<Config, String> {
    let llm = file.llm.unwrap_or_default();
    Ok(Config {
        base_url: args.base_url.or(llm.base_url).unwrap_or_else(|| "http://localhost:11434/v1".into()),
        model: args
            .model
            .or(llm.model)
            .ok_or_else(|| "model is required (--model / LLM_MODEL / [llm].model)".to_string())?,
        api_key: args.api_key.or(llm.api_key.filter(|key| !key.is_empty())),
        timezone: args.timezone.or(file.timezone).unwrap_or_else(|| "Asia/Kolkata".into()),
        think: args.think.or(file.think).unwrap_or(true),
        render: args.render.or(file.render).unwrap_or(RenderMode::Markdown),
        search: file.search.unwrap_or_default(),
        prompts: args.prompts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_args() -> Args {
        Args {
            config: None,
            base_url: None,
            model: None,
            api_key: None,
            timezone: None,
            think: None,
            render: None,
            prompts: vec![],
        }
    }

    #[test]
    fn file_values_used_when_cli_absent() {
        let file = parse_toml(
            r#"
            timezone = "America/Los_Angeles"
            think = false
            render = "plain"
            [llm]
            base_url = "http://file.example/v1"
            model = "from-file"
            api_key = "file-key"
            [search]
            base_url = "https://search.example"
            api_key = "tvly-test"
            "#,
        )
        .unwrap();
        let cfg = merge(empty_args(), file).unwrap();
        assert_eq!(cfg.base_url, "http://file.example/v1");
        assert_eq!(cfg.model, "from-file");
        assert_eq!(cfg.api_key.as_deref(), Some("file-key"));
        assert_eq!(cfg.timezone, "America/Los_Angeles");
        assert!(!cfg.think);
        assert_eq!(cfg.render, RenderMode::Plain);
        assert_eq!(cfg.search.base_url.as_deref(), Some("https://search.example"));
    }

    #[test]
    fn flag_overrides_file() {
        let file = parse_toml(
            "think = true\n[llm]\nbase_url = \"http://file.example/v1\"\nmodel = \"from-file\"\n",
        )
        .unwrap();
        let mut args = empty_args();
        args.base_url = Some("http://cli.example/v1".into());
        args.model = Some("from-cli".into());
        args.think = Some(false);
        let cfg = merge(args, file).unwrap();
        assert_eq!(cfg.base_url, "http://cli.example/v1");
        assert_eq!(cfg.model, "from-cli");
        assert!(!cfg.think);

        let mut args = empty_args();
        args.model = Some("from-cli".into());
        let cfg = merge(args, parse_toml("[llm]\napi_key = \"\"").unwrap()).unwrap();
        assert_eq!(cfg.api_key, None);
    }

    #[test]
    fn missing_file_falls_back_to_defaults() {
        let mut args = empty_args();
        args.model = Some("only-model".into());
        let cfg = merge(args, FileConfig::default()).unwrap();
        assert_eq!(cfg.base_url, "http://localhost:11434/v1");
        assert_eq!(cfg.timezone, "Asia/Kolkata");
        assert!(cfg.think);
        assert_eq!(cfg.render, RenderMode::Markdown);
        assert_eq!(cfg.search, Endpoint::default());
    }

    #[test]
    fn bad_toml_produces_error() {
        assert!(parse_toml("[[[not valid").is_err());
    }
}
