// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Standalone entry point for development: `SLOTH_BIN=path/to/sloth cargo run -- <folder>`.
//! A `sloth serve` subcommand is not wired into `sloth-cli` yet.

use clap::Parser;

#[derive(Parser)]
#[command(name = "sloth", version)]
struct Cli {
    #[command(flatten)]
    serve: sloth_serve::ServeArgs,
}

fn main() -> anyhow::Result<()> {
    sloth_serve::run_blocking(Cli::parse().serve)
}
