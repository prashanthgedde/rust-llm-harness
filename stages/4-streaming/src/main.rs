mod config;
mod datetime;
mod llm;
mod markdown;
mod prompt;
mod render;
mod tools;

use std::io::BufRead;

use clap::Parser;
use config::{Args, RenderMode};
use llm::Llm;
use markdown::MarkdownRenderer;
use render::{
    color_enabled_for_stdout, prepare_oneshot_prompt, write_repl_prompt, Renderer, TerminalRenderer,
};

fn make_renderer(mode: RenderMode) -> Box<dyn Renderer> {
    let terminal = TerminalRenderer::stdout();
    match mode {
        RenderMode::Plain => Box::new(terminal),
        RenderMode::Markdown => {
            Box::new(MarkdownRenderer::new(terminal, color_enabled_for_stdout()))
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Args::parse().resolve()?;
    let mut llm = Llm::new(&config)?;
    let color = color_enabled_for_stdout();

    // One-shot prompts from argv.
    for prompt in &config.prompts {
        prepare_oneshot_prompt(&mut std::io::stdout(), prompt, color)?;
        let mut renderer = make_renderer(config.render);
        llm.send_with_renderer(prompt, &mut *renderer).await?;
    }

    // Interactive REPL until `/quit` or EOF.
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();

    loop {
        write_repl_prompt(&mut std::io::stdout(), color)?;

        let Some(line) = lines.next() else {
            break;
        };
        let line = line?;
        let prompt = line.trim();
        if prompt.is_empty() {
            continue;
        }
        if prompt == "/quit" {
            break;
        }
        if prompt == "/context" {
            println!("{}", llm.context_summary());
            continue;
        }

        let mut renderer = make_renderer(config.render);
        if let Err(err) = llm.send_with_renderer(prompt, &mut *renderer).await {
            eprintln!("Error: {err}");
        }
    }

    Ok(())
}
