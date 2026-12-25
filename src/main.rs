use clap::{Parser, Subcommand};
mod commands;
mod core;

use commands::init::init_command;

/// A project management CLI tool
#[derive(Parser)]
#[command(name = "prj")]
#[command(about = "A project management CLI tool", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize a new project
    Init {
        /// Name(s) of the project
        #[arg(short, long, num_args = 1..)]
        name: Vec<String>,

        /// Path to the project directory containing project.toml
        #[arg(short, long)]
        project_path: Option<String>,
    },
}

fn main() {
    let cli = Cli::parse();

    match &cli.command {
        Commands::Init { name, project_path } => {
            init_command(name.clone(), project_path.clone());
        }
    }
}
