use std::fs;
use std::path::{Path, PathBuf};
use std::io;

/// Reads all directory names in the given path and returns them as a Vector of Strings.
/// 
/// This is ideal when the caller only cares about the names themselves (e.g., for 
/// validation, uniqueness checks, or display) rather than interacting with 
/// the directory contents.
pub fn list_dir_names<P: AsRef<Path>>(path: P) -> io::Result<Vec<String>> {
    let mut names = Vec::new();

    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        
        if file_type.is_dir() {
            // Convert OsString to String. 
            // We use to_str() which returns None if the name is not valid UTF-8.
            if let Some(name) = entry.file_name().to_str() {
                names.push(name.to_string());
            }
        }
    }

    Ok(names)
}

/// Parses directory names to find the maximum numerical value following a given prefix (id).
/// 
/// The function extracts the leading digits immediately after the prefix, 
/// allowing for postfixes (e.g., "s01_name" with id "s" returns 1).
pub fn get_max_id(names: &[String], id: &str) -> u32 {
    let mut max_id = 0;

    for name in names {
        if name.starts_with(id) {
            let sub = &name[id.len()..];
            
            // Extract leading digits
            let mut digits = String::new();
            for c in sub.chars() {
                if c.is_ascii_digit() {
                    digits.push(c);
                } else {
                    break; // Stop at the first non-digit character
                }
            }

            if !digits.is_empty() {
                if let Ok(num) = digits.parse::<u32>() {
                    if num > max_id {
                        max_id = num;
                    }
                }
            }
        }
    }

    max_id
}

/// Checks whether `name` contains an id of the form `<prefix><number>_<leaf>`,
/// where `<number>` has exactly `pad_width` digits.
///
/// If `pad_width` is 0, any non-empty run of digits is accepted.
///
/// For example:
/// - name="i001_some_text", prefix="i", pad_width=3 => true
/// - name="i01_some_text", prefix="i", pad_width=3 => false
/// - name="i001", prefix="i", pad_width=3 => false (no "_<leaf>" part)
/// - name="s001_some_text", prefix="i", pad_width=3 => false
pub fn is_id_in_name(name: &str, prefix: &str, pad_width: usize) -> bool {
    let rest = match name.strip_prefix(prefix) {
        Some(rest) => rest,
        None => return false,
    };

    // Digits are ASCII, so the char count equals the byte length of the digit run.
    let digits_len = rest.chars().take_while(|c| c.is_ascii_digit()).count();
    let valid_digits = if pad_width == 0 {
        digits_len > 0
    } else {
        digits_len == pad_width
    };
    if !valid_digits {
        return false;
    }

    match rest[digits_len..].strip_prefix('_') {
        Some(leaf) => !leaf.is_empty(),
        None => false,
    }
}

/// Creates a new directory in the base path following the pattern: id(max_num + 1)_leaf
/// 
/// If max_num is provided, it increments it and adds a '_' separator before the leaf.
/// If max_num is None, it simply concatenates id and leaf.
/// 
/// If pad_width > 0 and id is not empty, the number is zero-padded.
/// 
/// For example:
/// - base_path="/tmp", id="s", max_num=Some(10), leaf="name", pad_width=4 => "/tmp/s0011_name"
/// - base_path="/tmp", id="", max_num=Some(5), leaf="dir", pad_width=4 => "/tmp/0006_dir"
/// - base_path="/tmp", id="", max_num=None, leaf="data" => "/tmp/data"
/// - base_path="/tmp", id="s", max_num=None, leaf="name" => "/tmp/sname"
pub fn create_next_dir(base_path: &Path, id: &str, max_num: Option<u32>, leaf: &str, pad_width: usize) -> io::Result<PathBuf> {
    let dir_name = match max_num {
        Some(n) => {
            let num_str = if id.is_empty() || pad_width == 0 {
                (n + 1).to_string()
            } else {
                format!("{:0width$}", n + 1, width = pad_width)
            };
            format!("{}{}_{}", id, num_str, leaf)
        },
        None => format!("{}{}", id, leaf),
    };
    let target_path = base_path.join(dir_name);

    fs::create_dir_all(&target_path)?;
    Ok(target_path)
}

/// Creates a nested directory structure recursively.
/// 
/// For each level, it finds the current maximum index for the given ID in the 
/// current directory, then creates the next directory in the sequence.
/// 
/// If the base path does not exist, it will be created.
/// 
/// For example:
/// - base_path="/tmp", ids=["s", "m"], names=["one", "two"], pad_width=2
///   => creates "/tmp/s01_one/m01_two" (if starting from empty)
pub fn create_recursive_dirs(base_path: &Path, ids: &[String], names: &[String], pad_width: usize) -> io::Result<PathBuf> {
    if ids.len() != names.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "The number of IDs must match the number of names.",
        ));
    }

    // Ensure base path exists before we try to list its contents
    if !base_path.exists() {
        fs::create_dir_all(base_path)?;
    }

    let mut current_path = base_path.to_path_buf();

    for (id, name) in ids.iter().zip(names.iter()) {
        if is_id_in_name(name, id, pad_width) {
            // The name already contains the id, so use it as the directory name.
            let target = current_path.join(name);
            if !target.exists() {
                fs::create_dir_all(&target)?;
            }
            current_path = target;
        } else if id.is_empty() {
            // No id, so no number is calculated and the directory is just the name.
            current_path = create_next_dir(&current_path, id, None, name, pad_width)?;
        } else {
            // The name has no id, so number it after the highest existing id.
            let dir_names = list_dir_names(&current_path)?;
            let max_id = get_max_id(&dir_names, id);

            // create_next_dir uses create_dir_all, so an existing directory is reused.
            current_path = create_next_dir(&current_path, id, Some(max_id), name, pad_width)?;
        }
    }

    Ok(current_path)
}

/// Parses a task file name of the form `t<digits>_task.md` and returns the number.
fn parse_task_number(file_name: &str) -> Option<u32> {
    let digits = file_name.strip_prefix('t')?.strip_suffix("_task.md")?;
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u32>().ok()
}

/// Returns the highest number among the `t<N>_task.md` files in `dir`, or 0 if there are none.
pub fn next_task_number(dir: &Path) -> io::Result<u32> {
    let mut max_num = 0;

    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if let Some(name) = entry.file_name().to_str() {
            if let Some(num) = parse_task_number(name) {
                if num > max_num {
                    max_num = num;
                }
            }
        }
    }

    Ok(max_num)
}

/// Creates `count` empty task files `t<N>_task.md` in `dir`, numbered after the highest existing one.
///
/// The directory is created if it does not exist. With `count` 0, only the directory is created.
/// Files are created with `create_new`, so an existing file is never overwritten.
///
/// For example, with `t001_task.md` present, `count=2`, `width=3`
/// => creates `t002_task.md` and `t003_task.md`.
pub fn create_task_files(dir: &Path, count: usize, width: usize) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(dir)?;

    let start = next_task_number(dir)?;
    let mut created = Vec::with_capacity(count);

    for offset in 1..=count {
        let number = start + offset as u32;
        let path = dir.join(format!("t{:0width$}_task.md", number, width = width));
        fs::File::create_new(&path)?;
        created.push(path);
    }

    Ok(created)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use std::collections::HashSet;

    #[test]
    fn test_list_dir_names_and_uniqueness() {
        let dir = tempdir().unwrap();
        let root = dir.path();

        // Create some directories
        fs::create_dir(root.join("dir1")).unwrap();
        fs::create_dir(root.join("dir2")).unwrap();
        fs::create_dir(root.join("dir3")).unwrap();

        let names = list_dir_names(root).unwrap();
        
        // Check if names are correctly captured
        assert_eq!(names.len(), 3);
        assert!(names.contains(&"dir1".to_string()));

        // Uniqueness check logic
        let is_unique = names.len() == names.iter().collect::<HashSet<_>>().len();
        assert!(is_unique);
    }

    #[test]
    fn test_get_max_id_with_prefix() {
        let names = vec!["i0".to_string(), "i1".to_string(), "i02".to_string(), "i003".to_string()];
        assert_eq!(get_max_id(&names, "i"), 3);
    }

    #[test]
    fn test_get_max_id_no_prefix() {
        let names = vec!["0".to_string(), "01".to_string(), "002".to_string(), "0003".to_string()];
        assert_eq!(get_max_id(&names, ""), 3);
    }

    #[test]
    fn test_get_max_id_with_si_prefix() {
        let names = vec!["si1".to_string(), "si02".to_string(), "si003".to_string()];
        assert_eq!(get_max_id(&names, "si"), 3);
    }

    #[test]
    fn test_get_max_id_with_postfix() {
        let names = vec!["s01_name".to_string(), "s02_another".to_string(), "s10_last".to_string()];
        assert_eq!(get_max_id(&names, "s"), 10);
    }

    #[test]
    fn test_is_id_in_name() {
        // Matching ids with exact padding width
        assert!(is_id_in_name("i001_some_text", "i", 3));
        assert!(is_id_in_name("si0042_name", "si", 4));

        // Wrong number of digits for the padding width
        assert!(!is_id_in_name("i01_some_text", "i", 3));
        assert!(!is_id_in_name("i0001_some_text", "i", 3));

        // Missing "_<leaf>" part
        assert!(!is_id_in_name("i001", "i", 3));
        assert!(!is_id_in_name("i001_", "i", 3));

        // Different prefix or no digits
        assert!(!is_id_in_name("s001_some_text", "i", 3));
        assert!(!is_id_in_name("i_some_text", "i", 3));
        assert!(!is_id_in_name("abc", "i", 3));

        // Zero pad width accepts any run of digits
        assert!(is_id_in_name("i1_name", "i", 0));
        assert!(is_id_in_name("i001_name", "i", 0));
        assert!(!is_id_in_name("i_name", "i", 0));

        // Empty prefix
        assert!(is_id_in_name("001_name", "", 3));
        assert!(is_id_in_name("1_name", "", 0));
        assert!(is_id_in_name("001_name", "", 0));
        assert!(!is_id_in_name("name", "", 0));
        assert!(!is_id_in_name("_name", "", 0));
    }

    #[test]
    fn test_get_max_id_empty_or_invalid() {
        let names = vec!["abc".to_string(), "def".to_string()];
        assert_eq!(get_max_id(&names, "i"), 0);
        assert_eq!(get_max_id(&names, ""), 0);
    }

    #[test]
    fn test_create_next_dir() {
        let dir = tempdir().unwrap();
        let root = dir.path();

        // Test with prefix and padding
        let path1 = create_next_dir(root, "s", Some(10), "name", 4).unwrap();
        assert_eq!(path1, root.join("s0011_name"));
        assert!(path1.exists());

        // Test without prefix (no padding)
        let path2 = create_next_dir(root, "", Some(5), "dir", 4).unwrap();
        assert_eq!(path2, root.join("6_dir"));
        assert!(path2.exists());

        // Test with complex prefix
        let path3 = create_next_dir(root, "module_", Some(1), "_data", 2).unwrap();
        assert_eq!(path3, root.join("module_02__data"));
        assert!(path3.exists());
    }

    #[test]
    fn test_create_recursive_dirs() {
        let dir = tempdir().unwrap();
        let root = dir.path();

        let ids = vec!["s".to_string(), "m".to_string(), "p".to_string()];
        let names = vec!["one".to_string(), "two".to_string(), "three".to_string()];

        let final_path = create_recursive_dirs(root, &ids, &names, 2).unwrap();

        // Expected: root/s01_one/m01_two/p01_three
        assert_eq!(final_path, root.join("s01_one/m01_two/p01_three"));
        assert!(final_path.exists());

        // Test second iteration (incrementing indices)
        let final_path2 = create_recursive_dirs(root, &ids, &names, 2).unwrap();
        // Expected: root/s02_one/m01_two/p01_three
        assert_eq!(final_path2, root.join("s02_one/m01_two/p01_three"));
        assert!(final_path2.exists());
    }

    #[test]
    fn test_create_recursive_dirs_empty_id() {
        let dir = tempdir().unwrap();
        let root = dir.path();

        // An empty id gives the plain name, with no number calculated.
        let ids = vec!["".to_string(), "m".to_string()];
        let names = vec!["data".to_string(), "two".to_string()];

        let final_path = create_recursive_dirs(root, &ids, &names, 2).unwrap();
        assert_eq!(final_path, root.join("data/m01_two"));
        assert!(final_path.exists());
    }

    #[test]
    fn test_create_recursive_dirs_name_with_id() {
        let dir = tempdir().unwrap();
        let root = dir.path();

        // The first name already contains its id, so it is used as-is.
        let ids = vec!["s".to_string(), "m".to_string()];
        let names = vec!["s007_one".to_string(), "two".to_string()];

        let final_path = create_recursive_dirs(root, &ids, &names, 3).unwrap();
        assert_eq!(final_path, root.join("s007_one/m001_two"));
        assert!(final_path.exists());

        // Running again reuses the existing "s007_one" directory.
        let final_path2 = create_recursive_dirs(root, &ids, &names, 3).unwrap();
        assert_eq!(final_path2, root.join("s007_one/m002_two"));
        assert!(final_path2.exists());
    }

    #[test]
    fn test_parse_task_number() {
        assert_eq!(parse_task_number("t001_task.md"), Some(1));
        assert_eq!(parse_task_number("t12_task.md"), Some(12));
        assert_eq!(parse_task_number("t_task.md"), None);
        assert_eq!(parse_task_number("t001_task.txt"), None);
        assert_eq!(parse_task_number("x001_task.md"), None);
        assert_eq!(parse_task_number("t0a1_task.md"), None);
    }

    #[test]
    fn test_next_task_number() {
        let dir = tempdir().unwrap();
        let root = dir.path();

        // Empty directory starts at 0
        assert_eq!(next_task_number(root).unwrap(), 0);

        // Highest existing number is used, unrelated files are ignored
        fs::write(root.join("t001_task.md"), "").unwrap();
        fs::write(root.join("t007_task.md"), "").unwrap();
        fs::write(root.join("notes.md"), "").unwrap();
        assert_eq!(next_task_number(root).unwrap(), 7);
    }

    #[test]
    fn test_create_task_files() {
        let dir = tempdir().unwrap();
        let module_dir = dir.path().join("tasks/i01_my_idea/si01_my_subidea");

        // Zero tasks: directory is created, no files
        let none = create_task_files(&module_dir, 0, 3).unwrap();
        assert!(none.is_empty());
        assert!(module_dir.is_dir());
        assert_eq!(list_dir_names(&module_dir).unwrap().len(), 0);

        // First batch starts at t001
        let first = create_task_files(&module_dir, 1, 3).unwrap();
        assert_eq!(first, vec![module_dir.join("t001_task.md")]);
        assert!(module_dir.join("t001_task.md").is_file());

        // Next batch continues after the existing t001
        let second = create_task_files(&module_dir, 3, 3).unwrap();
        assert_eq!(
            second,
            vec![
                module_dir.join("t002_task.md"),
                module_dir.join("t003_task.md"),
                module_dir.join("t004_task.md"),
            ]
        );
    }

    #[test]
    fn test_create_task_files_width() {
        let dir = tempdir().unwrap();
        let module_dir = dir.path().join("m");

        let created = create_task_files(&module_dir, 2, 2).unwrap();
        assert_eq!(created, vec![module_dir.join("t01_task.md"), module_dir.join("t02_task.md")]);
    }
}
