use std::{fs, io};
use std::path::Path;

use super::{io_error, FileTable};

fn wildcard_match(pattern: &str, name: &str) -> bool {
    let pattern = if pattern == "*.*" { "*" } else { pattern };

    let pattern = pattern.to_ascii_lowercase();
    let name = name.to_ascii_lowercase();
    let chars: Vec<char> = name.chars().collect();

    let mut dp = vec![false; chars.len() + 1];

    dp[0] = true;

    for p in pattern.chars() {
        if p == '*' {
            for index in 1..=chars.len() {
                dp[index] |= dp[index - 1];
            }
        } else {
            for index in (1..=chars.len()).rev() {
                dp[index] = dp[index - 1] && (p == '?' || p == chars[index - 1]);
            }

            dp[0] = false;
        }
    }

    dp[chars.len()]
}

impl FileTable {
    pub fn kill(&self, path: &str) -> Result<(), String> {
        if path.is_empty() || path.contains('*') || path.contains('?') {
            return Err("Bad file name".into());
        }

        let path = Path::new(path);

        self.ensure_closed(path)?;

        fs::remove_file(path).map_err(io_error)
    }

    pub fn rename(&self, source: &str, destination: &str) -> Result<(), String> {
        let source = Path::new(source);
        let destination = Path::new(destination);

        self.ensure_closed(source)?;

        match fs::symlink_metadata(destination) {
            Ok(_) => {
                return Err("File already exists".into());
            }

            Err(e) if e.kind() == io::ErrorKind::NotFound => {}

            Err(e) => {
                return Err(io_error(e));
            }
        }

        fs::rename(source, destination).map_err(io_error)
    }

    pub fn list_files(&self, spec: &str) -> Result<Vec<String>, String> {
        let path = Path::new(spec);

        let (directory, pattern) = if path.is_dir() {
            (path, "*")
        } else {
            let directory = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            let pattern = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("*");

            (directory, pattern)
        };

        let mut names = Vec::new();

        for entry in fs::read_dir(directory).map_err(io_error)? {
            let entry = entry.map_err(io_error)?;
            let name = entry.file_name().to_string_lossy().into_owned();

            if wildcard_match(pattern, &name) {
                let kind = entry.file_type().map_err(io_error)?;

                if kind.is_dir() {
                    names.push(format!("{name}/"));
                } else {
                    names.push(name);
                }
            }
        }

        names.sort();

        Ok(names)
    }
}
