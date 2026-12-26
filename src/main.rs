mod cli;
mod config;
mod platform;
mod provider;
mod tui;

fn main() -> anyhow::Result<()> {
    cli::run()
}
