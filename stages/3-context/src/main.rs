mod config;
mod datetime;
mod llm;
mod prompt;
mod tools;

use std::io::{BufRead, Write};

use clap::Parser;
use config::Config;
use llm::Llm;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::parse();

    // Initialize the connection once and reuse it for every prompt.
    let mut llm = Llm::new(&config)?;

    // Send any prompts passed on the command line first.
    for prompt in &config.prompts {
        let reply = llm.send(prompt).await?;
        println!("Q: {prompt}\nA: {reply}\n");
    }

    // Interactive loop: read lines from stdin until "/quit" or EOF.
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();

    loop {
        print!("> ");
        std::io::stdout().flush()?;

        let Some(line) = lines.next() else {
            break; // EOF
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

        match llm.send(prompt).await {
            Ok(reply) => println!("A: {reply}\n"),
            Err(err) => println!("Error: {err}\n"),
        }
    }

    Ok(())
}
