use clap::Parser;

/// Convert files on this PC. Nothing is uploaded, and your originals are never changed.
#[derive(Debug, Parser)]
#[command(name = "quintray", version = quintray_core::VERSION)]
struct Cli {}

fn main() {
    let Cli {} = Cli::parse();
}
