use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

/// Checks if the given path is a git repository.
pub fn check_repo(path: &Path) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("rev-parse")
        .arg("--is-inside-work-tree")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// Creates a git worktree for a task inside `repo_dir`, sets up a sparse checkout
/// when `levels > 1`, and symlinks the task file into the worktree.
///
/// `final_path` is the module directory inside the repository, used to determine
/// the sparse-checkout path relative to `repo_dir`.
pub fn create_worktree(
    repo_dir: &Path,
    worktree_dir: &Path,
    final_path: &Path,
    task_path: &Path,
    task_id: &str,
    levels: usize,
    sources: &[String],
) -> Result<(), String> {
    let file_name = task_path
        .file_name()
        .ok_or_else(|| "Invalid task file name".to_string())?
        .to_str()
        .ok_or_else(|| "Invalid UTF-8 in task file name".to_string())?;

    let absolute_worktree_dir = worktree_dir.to_path_buf();
    let absolute_repo_dir = repo_dir.to_path_buf();

    if worktree_dir.exists() {
        if worktree_dir.join(".git").exists() {
            println!("Worktree directory already exists and is valid: {:?}", worktree_dir);
            return Ok(());
        } else {
            println!("Found leftover empty worktree directory: {:?}. Removing it.", worktree_dir);
            fs::remove_dir_all(worktree_dir).map_err(|e| format!("Failed to remove leftover directory: {}", e))?;
        }
    }

    println!("Creating git worktree for task {} at {:?}", task_id, worktree_dir);
    println!("Absolute worktree dir: {:?}", absolute_worktree_dir);
    println!("Absolute repo dir: {:?}", absolute_repo_dir);

    let mut git_cmd = Command::new("git");
    git_cmd.current_dir(&absolute_repo_dir);
    git_cmd.arg("worktree").arg("add");

    let branch_name = format!("task_{}", task_id);
    git_cmd.arg("-b").arg(&branch_name);

    if levels > 1 {
        git_cmd.arg("--no-checkout");
    } else {
        git_cmd.arg("--detach");
    }

    git_cmd.arg(&absolute_worktree_dir);
    git_cmd.arg("HEAD");

    let output = git_cmd.output().map_err(|e| format!("Failed to execute 'git worktree add': {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "'git worktree add' failed for task {}: {}. Stderr: {}",
            task_id,
            output.status,
            stderr
        ));
    }

    if levels > 1 {
        let module_path_in_repo = final_path
            .strip_prefix(repo_dir)
            .map_err(|_| "final_path is not inside repo_dir_path".to_string())?;

        let mut sparse_cmd = Command::new("git");
        sparse_cmd.arg("-C").arg(&absolute_worktree_dir).arg("sparse-checkout").arg("set");

        sparse_cmd.arg(module_path_in_repo);
        for source in sources {
            sparse_cmd.arg(source);
        }

        let sparse_output = sparse_cmd
            .output()
            .map_err(|e| format!("Failed to execute 'git sparse-checkout set': {}", e))?;
        if !sparse_output.status.success() {
            let stderr = String::from_utf8_lossy(&sparse_output.stderr);
            return Err(format!(
                "'git sparse-checkout set' failed for task {}: {}. Stderr: {}",
                task_id,
                sparse_output.status,
                stderr
            ));
        }
    }

    let symlink_path = worktree_dir.join(file_name);
    symlink(task_path, symlink_path)
        .map_err(|e| format!("Failed to create symlink for task {}: {}", task_id, e))?;

    Ok(())
}
