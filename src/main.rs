mod cli;
mod config;
mod platform;
mod tui;

fn main() -> anyhow::Result<()> {
    cli::run()
}
