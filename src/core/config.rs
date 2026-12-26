use serde::Deserialize;
use std::fs;

/// Default zero-padding width for task file numbers (`t001_task.md`).
pub const DEFAULT_TASK_PAD_WIDTH: usize = 3;

#[derive(Debug, Deserialize)]
#[serde(from = "RawProjectConfig")]
pub struct ProjectConfig {
    pub repo_name: String,
    pub levels: usize,
    pub prefixes: Vec<String>,
    pub base_module_path: String,
    pub pad_width: usize,
    pub task_pad_width: usize,
    pub sources: Vec<String>,
}

#[derive(Deserialize)]
struct RawProjectConfig {
    structure: String,
    #[serde(alias = "padWidth")]
    pad_width: Option<usize>,
    #[serde(alias = "taskPadWidth")]
    task_pad_width: Option<usize>,
    #[serde(default)]
    sources: Vec<String>,
}

impl From<RawProjectConfig> for ProjectConfig {
    fn from(raw: RawProjectConfig) -> Self {
        let parts: Vec<&str> = raw.structure.split('/').collect();
        let repo_name = parts.first().cloned().unwrap_or("").to_string();
        let star_count = raw.structure.chars().filter(|&c| c == '*').count();
        let levels = star_count + 1;
        
        let mut prefixes = Vec::new();
        for part in &parts {
            if let Some(idx) = part.find('*') {
                prefixes.push(part[..idx].to_string());
            }
        }
        
        // Find the base path (all segments before the first '*' occurs)
        let mut base_parts = Vec::new();
        for part in &parts {
            if part.contains('*') {
                break;
            }
            base_parts.push(*part);
        }
        let base_module_path = base_parts.join("/");
        
        // If any id is not empty and pad_width is not set, default pad_width to 2.
        let has_non_empty_prefix = prefixes.iter().any(|p| !p.is_empty());
        let pad_width = match raw.pad_width {
            Some(width) => width,
            None if has_non_empty_prefix => 2,
            None => 0,
        };
        
        // Task file padding: use the config value if set, otherwise the default.
        let task_pad_width = raw.task_pad_width.unwrap_or(DEFAULT_TASK_PAD_WIDTH);
        
        ProjectConfig {
            repo_name,
            levels,
            prefixes,
            base_module_path,
            pad_width,
            task_pad_width,
            sources: raw.sources,
        }
    }
}

pub fn read_project_config(path: &str) -> Result<ProjectConfig, Box<dyn std::error::Error>> {
    println!("Core: Reading '{}'...", path);
    let content = fs::read_to_string(path)?;
    let config: ProjectConfig = toml::from_str(&content)?;
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    use tempfile::tempdir;

    #[test]
    fn test_read_project_config_base_module_path() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("project.toml");
        let mut file = File::create(&file_path).unwrap();
        
        // Case 1: Multiple static segments
        writeln!(file, "structure = \"repo/modules/i*/si*\"\npad_width = 4").unwrap();
        let config = read_project_config(file_path.to_str().unwrap()).unwrap();
        assert_eq!(config.base_module_path, "repo/modules");
        assert_eq!(config.pad_width, 4);

        // Case 2: Only one static segment
        let file_path2 = dir.path().join("project2.toml");
        let mut file2 = File::create(&file_path2).unwrap();
        writeln!(file2, "structure = \"repo/i*/si*\"\npad_width = 2").unwrap();
        let config2 = read_project_config(file_path2.to_str().unwrap()).unwrap();
        assert_eq!(config2.base_module_path, "repo");
        assert_eq!(config2.pad_width, 2);

        // Case 3: No wildcards
        let file_path3 = dir.path().join("project3.toml");
        let mut file3 = File::create(&file_path3).unwrap();
        writeln!(file3, "structure = \"repo/modules/static\"\npad_width = 0").unwrap();
        let config3 = read_project_config(file_path3.to_str().unwrap()).unwrap();
        assert_eq!(config3.base_module_path, "repo/modules/static");
        assert_eq!(config3.pad_width, 0);
    }

    #[test]
    fn test_pad_width_default() {
        // Non-empty prefix and no pad_width: default to 2
        let config: ProjectConfig = toml::from_str("structure = \"repo/i*/si*\"").unwrap();
        assert_eq!(config.pad_width, 2);

        // Only empty prefixes and no pad_width: stays 0
        let config2: ProjectConfig = toml::from_str("structure = \"repo/*/*\"").unwrap();
        assert_eq!(config2.pad_width, 0);

        // Explicit pad_width is kept, even when prefixes are non-empty
        let config3: ProjectConfig = toml::from_str("structure = \"repo/i*\"\npad_width = 5").unwrap();
        assert_eq!(config3.pad_width, 5);
    }

    #[test]
    fn test_task_pad_width_default_and_override() {
        // Not set: default to 3
        let config: ProjectConfig = toml::from_str("structure = \"repo/i*/si*\"").unwrap();
        assert_eq!(config.task_pad_width, 3);

        // Set with the camelCase alias
        let config2: ProjectConfig = toml::from_str("structure = \"repo/i*\"\ntaskPadWidth = 5").unwrap();
        assert_eq!(config2.task_pad_width, 5);

        // Set with the snake_case field name
        let config3: ProjectConfig = toml::from_str("structure = \"repo/i*\"\ntask_pad_width = 2").unwrap();
        assert_eq!(config3.task_pad_width, 2);
    }
}
