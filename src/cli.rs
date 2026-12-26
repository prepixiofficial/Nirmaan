use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Debug, Clone, ValueEnum)]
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
                println!("Nirmaan {mode:?} mode");
                println!("Provider/model execution is not configured yet.");
                println!("Prompt: {prompt}");
                Ok(())
            } else {
                launch_tui(&cwd, mode)
            }
        }
    }
}

fn launch_tui(_cwd: &std::path::Path, mode: Mode) -> anyhow::Result<()> {
    println!("Nirmaan v{}", env!("CARGO_PKG_VERSION"));
    println!("Surface: {:?}", mode);
    println!("This experimental TUI is ready. Use --prompt for one-shot output or a subcommand.");
    println!("Run `nirmaan --help` for commands.");
    Ok(())
}
