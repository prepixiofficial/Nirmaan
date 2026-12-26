use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

use crate::provider::ModelProvider;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Mode {
    Plan,
    Interactive,
    Autonomous,
}

#[derive(Debug, Parser)]
#[command(
    name = "nirmaan",
    version,
    about = "A cross-platform terminal coding agent"
)]
pub struct Cli {
    /// Working directory
    #[arg(short = 'C', long)]
    pub cwd: Option<PathBuf>,

    /// Agent operating mode
    #[arg(short, long, value_enum, default_value = "interactive")]
    pub mode: Mode,

    /// One-shot prompt instead of launching the TUI
    #[arg(short, long)]
    pub prompt: Option<String>,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Initialize project-local Nirmaan configuration
    Init,
    /// Inspect and configure settings
    Config,
    /// Inspect and configure model providers
    Models,
    /// List local built-in skills
    Skills,
    /// Diagnose the local installation
    Doctor,
}

pub fn run() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let mode = cli.mode;
    let cwd = cli
        .cwd
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());

    match cli.command {
        Some(Commands::Init) => crate::config::init_project(&cwd),
        Some(Commands::Config) => crate::config::show_config(&cwd),
        Some(Commands::Models) => crate::config::show_models(),
        Some(Commands::Skills) => {
            println!("Built-in skills: none in this experimental release");
            Ok(())
        }
        Some(Commands::Doctor) => crate::platform::doctor(&cwd),
        None => {
            if let Some(prompt) = cli.prompt {
                execute_prompt(&cwd, mode, &prompt)
            } else {
                launch_tui(&cwd, mode)
            }
        }
    }
}

fn launch_tui(cwd: &std::path::Path, mode: Mode) -> anyhow::Result<()> {
    crate::tui::run(cwd, mode)
}

fn execute_prompt(cwd: &std::path::Path, mode: Mode, prompt: &str) -> anyhow::Result<()> {
    println!("Nirmaan {:?} mode", mode);

    let config_path = cwd.join(".nirmaan/config.toml");
    let config = match crate::config::Config::load(&config_path)? {
        Some(config) => config,
        None => {
            println!("No project config found. Run `nirmaan init`.");
            return Ok(());
        }
    };

    if config.model.model.trim().is_empty() {
        println!("No model selected. Set `[model].model` in .nirmaan/config.toml.");
        return Ok(());
    }

    let runtime = tokio::runtime::Runtime::new()?;
    let provider = crate::provider::OpenAiCompatibleProvider::new(
        config.model.base_url,
        std::env::var("NIRMAAN_API_KEY").ok(),
    );
    let result = runtime.block_on(provider.chat(crate::provider::ChatRequest {
        model: config.model.model,
        messages: vec![crate::provider::ChatMessage {
            role: "user".into(),
            content: prompt.into(),
        }],
    }));

    match result {
        Ok(response) => println!("{}", response.content),
        Err(error) => {
            return Err(anyhow::anyhow!(
                "Provider request failed: {error}\nRetry only after checking the provider URL, model, and credentials."
            ));
        }
    }
    Ok(())
}
