mod config;
mod llm;
mod prompt;

use clap::Parser;
use config::Config;
use llm::Llm;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::parse();

    let llm = Llm::new(&config)?;

    let reply = llm.send(&config.prompt).await?;
    println!("{reply}");

    Ok(())
}
