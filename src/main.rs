mod cli;
mod config;
mod context;
mod memory;
mod permission;
mod platform;
mod provider;
mod runtime;
mod skills;
mod tools;
mod tui;
mod web;

fn main() -> anyhow::Result<()> {
    cli::run()
}
