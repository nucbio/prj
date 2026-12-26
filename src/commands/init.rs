use crate::core::config::read_project_config;
use crate::core::files::{create_recursive_dirs, create_task_files};
use crate::core::git::{check_repo, create_worktree};
use std::env;
use std::path::{Path, PathBuf};

/// Initializes the module directory structure and creates `task_count` task files in it.
///
/// Returns `(final_path, module_path)`:
/// - `final_path` is the created module directory inside the repo.
/// - `module_path` is `final_path` relative to the base module path,
///   e.g. `i01_my_idea/si01_my_subidea`.
///
/// The task files are created in `<project_root>/tasks/<module_path>/`.
pub fn init_command(
    names: Vec<String>,
    project_path: Option<String>,
    task_count: usize,
) -> Result<(PathBuf, PathBuf), String> {
    let project_root = match project_path {
        Some(path) => std::fs::canonicalize(Path::new(&path)).map_err(|e| format!("Failed to canonicalize project_path: {}", e))?,
        None => std::fs::canonicalize(env::current_dir().map_err(|e| format!("Failed to get current directory: {}", e))?)
            .map_err(|e| format!("Failed to canonicalize current directory: {}", e))?,
    };

    let project_toml_path = project_root.join("project.toml");

    // 1. Check if project.toml exists
    if !project_toml_path.exists() {
        return Err(format!("project.toml not found at {:?}", project_toml_path));
    }

    let config_path = project_toml_path
        .to_str()
        .ok_or_else(|| format!("project.toml path is not valid UTF-8: {:?}", project_toml_path))?;
    let config = read_project_config(config_path)
        .map_err(|e| format!("Error reading project config: {}", e))?;

    let repo_dir_path = project_root.join(&config.repo_name);

    // 2. Check if repo exists and is a git repo
    if !repo_dir_path.exists() {
        return Err(format!(
            "'{}' directory not found at {:?}",
            config.repo_name, repo_dir_path
        ));
    }

    if !check_repo(&repo_dir_path) {
        return Err(format!("{:?} is not a valid git repository.", repo_dir_path));
    }

    if names.len() != config.levels - 1 {
        return Err("number of names is not equal to the number of leafs.".to_string());
    }

    println!("Running 'prj init' for project: {:?} with names: {:?}", config.repo_name, names);

    // The base_module_path is relative to the project directory.
    let base_path = project_root.join(&config.base_module_path);

    let final_path = create_recursive_dirs(&base_path, &config.prefixes, &names, config.pad_width)
        .map_err(|e| format!("Error creating directory structure: {}", e))?;

    // Module path is the part of final_path below base_path.
    let module_path = final_path
        .strip_prefix(&base_path)
        .map_err(|_| {
            format!(
                "{:?} is not inside base module path {:?}",
                final_path, base_path
            )
        })?
        .to_path_buf();

    // Task files go to <project_root>/tasks/<module_path>/ with the configured padding.
    let tasks_dir = project_root.join("tasks").join(&module_path);
    let created = create_task_files(&tasks_dir, task_count, config.task_pad_width)
        .map_err(|e| format!("Error creating task files in {:?}: {}", tasks_dir, e))?;

    for task in &created {
        println!("Created task file: {:?}", task);
    }

    // 3. Create git worktrees for each task
    for task_path in &created {
        let file_name = task_path.file_name().ok_or_else(|| "Invalid task file name".to_string())?.to_str().ok_or_else(|| "Invalid UTF-8 in task file name".to_string())?;
        let task_id = file_name.split('_').next().ok_or_else(|| "Invalid task file name".to_string())?;

        let worktree_dir = project_root.join("worktrees").join(&module_path).join(task_id);

        create_worktree(
            &repo_dir_path,
            &worktree_dir,
            &final_path,
            task_path,
            task_id,
            config.levels,
            &config.sources,
        )?;
    }

    Ok((final_path, module_path))
}
