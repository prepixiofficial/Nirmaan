mod cli;
mod config;
mod permission;
mod platform;
mod provider;
mod runtime;
mod tools;
mod tui;

fn main() -> anyhow::Result<()> {
    cli::run()
}
