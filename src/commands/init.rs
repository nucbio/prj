use crate::core::config::{read_config, read_project_config};
use crate::core::files::create_recursive_dirs;
use std::env;
use std::path::Path;
use std::process;

pub fn init_command(names: Vec<String>, project_path: Option<String>) {
    read_config();

    let project_root = match project_path {
        Some(path) => Path::new(&path).to_path_buf(),
        None => env::current_dir().unwrap_or_else(|_| panic!("Failed to get current directory")),
    };

    let project_toml_path = project_root.join("project.toml");

    // 1. Check if project.toml exists
    if !project_toml_path.exists() {
        eprintln!("Error: project.toml not found at {:?}", project_toml_path);
        process::exit(1);
    }

    let config = match read_project_config(project_toml_path.to_str().unwrap()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error reading project config: {}", e);
            process::exit(1);
        }
    };

    let repo_dir_path = project_root.join(&config.repo_name);

    // 2. Check if repo exists and is a git repo
    if !repo_dir_path.exists() {
        eprintln!("Error: '{}' directory not found at {:?}", config.repo_name, repo_dir_path);
        process::exit(1);
    }

    if !crate::core::files::check_repo(&repo_dir_path) {
        eprintln!("Error: {:?} is not a valid git repository.", repo_dir_path);
        process::exit(1);
    }


    if names.len() != config.levels - 1 {
        eprintln!("Error: number of names is not equal to the number of leafs.");
        process::exit(1);
    }

    println!("Running 'prj init' for project: {:?} with names: {:?}", config.repo_name, names);
    
    // The base_module_path is relative to the project directory.
    let base_path = project_root.join(&config.base_module_path);

    match create_recursive_dirs(&base_path, &config.prefixes, &names, config.pad_width) {
        Ok(final_path) => println!("Successfully initialized directory structure at: {:?}", final_path),
        Err(e) => {
            eprintln!("Error creating directory structure: {}", e);
            process::exit(1);
        }
    }
}
