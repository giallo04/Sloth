//! Standalone entry point for development: `SLOTH_BIN=path/to/sloth cargo run -- <folder>`.
//! In the product the same code runs as `sloth serve`.

use clap::Parser;

#[derive(Parser)]
#[command(name = "sloth-serve", version)]
struct Cli {
    #[command(flatten)]
    serve: sloth_serve::ServeArgs,
}

fn main() -> anyhow::Result<()> {
    sloth_serve::run_blocking(Cli::parse().serve)
}
