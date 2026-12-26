use clap::{Parser, Subcommand};
use std::process;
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

        /// Number of task files to create in the module's tasks directory (0 creates none)
        #[arg(short = 't', long, default_value_t = 1)]
        tasks: usize,
    },
}

fn main() {
    let cli = Cli::parse();

    match &cli.command {
        Commands::Init { name, project_path, tasks } => {
            match init_command(name.clone(), project_path.clone(), *tasks) {
                Ok((final_path, _module_path)) => {
                    println!("Successfully initialized directory structure at: {:?}", final_path);
                }
                Err(e) => {
                    eprintln!("Error: {}", e);
                    process::exit(1);
                }
            }
        }
    }
}
