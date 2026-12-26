use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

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
    /// Inspect controlled tool capabilities and policies
    Tools,
    /// Inspect or clear project memory
    Memory {
        /// Remove project memory
        #[arg(long)]
        clear: bool,
    },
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
        Some(Commands::Skills) => crate::skills::show_skills(&cwd),
        Some(Commands::Doctor) => crate::platform::doctor(&cwd),
        Some(Commands::Tools) => show_tools(&cwd, mode),
        Some(Commands::Memory { clear }) => show_memory(&cwd, clear),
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

fn show_tools(cwd: &std::path::Path, mode: Mode) -> anyhow::Result<()> {
    println!("Controlled tools");
    let workspace = crate::tools::Workspace::open(cwd)?;
    println!("Workspace: {}", workspace.root().display());

    let actions = [
        crate::permission::Action::Read,
        crate::permission::Action::Search,
        crate::permission::Action::Write,
        crate::permission::Action::Move,
        crate::permission::Action::Delete,
        crate::permission::Action::RunCommand,
    ];
    for action in actions {
        println!(
            "{:?}: {:?}",
            action,
            crate::permission::decision(mode, action)
        );
    }

    if let Ok(manifest) = workspace.read_file(std::path::Path::new("Cargo.toml")) {
        println!("Workspace manifest readable: {} bytes", manifest.len());
    } else {
        println!("Workspace manifest: unavailable");
    }
    match workspace.search("Nirmaan") {
        Ok(matches) => println!("Nirmaan text matches: {}", matches.len()),
        Err(error) => println!("Search unavailable: {error}"),
    }

    match crate::tools::run_command("rustc --version", cwd) {
        Ok(output) => println!(
            "Rust: {} (exit {:?}, stderr {} bytes)",
            output.stdout.trim(),
            output.exit_code,
            output.stderr.len()
        ),
        Err(error) => println!("Rust probe: {error}"),
    }
    Ok(())
}

fn show_memory(cwd: &std::path::Path, clear: bool) -> anyhow::Result<()> {
    if clear {
        crate::memory::clear(cwd)?;
        println!("Project memory cleared.");
        return Ok(());
    }

    match crate::memory::read(cwd)? {
        Some(memory) => {
            println!("Project memory: {}", memory.path.display());
            println!("{}", memory.content);
        }
        None => {
            let path = crate::memory::write(
                cwd,
                "# Project memory\n\nAdd durable project conventions and architecture notes here.\n",
            )?;
            println!("Initialized project memory: {}", path.display());
        }
    }
    Ok(())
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
    let result = runtime.block_on(crate::runtime::run(
        &provider,
        cwd,
        mode,
        &config.model.model,
        prompt,
    ));

    match result {
        Ok(outcome) => {
            for step in &outcome.steps {
                println!("{}: {}", step.status, step.summary);
            }
            println!("{}", outcome.final_text);
        }
        Err(error) => {
            return Err(anyhow::anyhow!(
                "Provider request failed: {error}\nRetry only after checking the provider URL, model, and credentials."
            ));
        }
    }
    Ok(())
}
