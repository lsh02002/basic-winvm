use super::{compile, Chunk};
use crate::scanner::{scan, Token};
use std::{
    collections::HashSet,
    fmt,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileDiagnostic {
    pub file: Option<PathBuf>,
    pub line: Option<usize>,
    pub message: String,
}

impl CompileDiagnostic {
    fn at(file: &Path, line: Option<usize>, message: impl Into<String>) -> Self {
        Self {
            file: Some(file.to_owned()),
            line,
            message: message.into(),
        }
    }

    fn global(message: impl Into<String>) -> Self {
        Self {
            file: None,
            line: None,
            message: message.into(),
        }
    }
}

impl fmt::Display for CompileDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(file) = &self.file {
            write!(f, "{}", file.display())?;
            if let Some(line) = self.line {
                write!(f, ":{line}")?;
            }
            write!(f, ": ")?;
        }
        f.write_str(&self.message)
    }
}

#[derive(Default)]
struct Loader {
    loaded: HashSet<PathBuf>,
    active: Vec<PathBuf>,
    source: String,
    origins: Vec<(PathBuf, usize)>,
}

impl Loader {
    fn load(&mut self, path: &Path, imported: bool) -> Result<(), CompileDiagnostic> {
        let path = path
            .canonicalize()
            .map_err(|e| CompileDiagnostic::at(path, None, e.to_string()))?;

        if self.active.contains(&path) {
            return Err(CompileDiagnostic::at(&path, None, "circular IMPORT"));
        }
        if self.loaded.contains(&path) {
            return Ok(());
        }
        if self.active.len() >= 64 {
            return Err(CompileDiagnostic::at(
                &path,
                None,
                "IMPORT nesting limit exceeded",
            ));
        }

        self.active.push(path.clone());

        let source = std::fs::read_to_string(&path)
            .map_err(|e| CompileDiagnostic::at(&path, None, e.to_string()))?;

        let mut body = Vec::new();
        let mut seen_code = false;
        let mut starts_module = false;
        let mut ends_module = false;
        let mut module_count = 0;
        let mut end_count = 0;

        for (index, raw) in source.lines().enumerate() {
            let line = index + 1;
            let tokens = scan(raw.trim_start_matches('\u{feff}').trim())
                .map_err(|e| CompileDiagnostic::at(&path, Some(line), e))?;

            match tokens.as_slice() {
                [Token::Import, Token::StringLit(file), Token::Eof] if !seen_code => {
                    let relative = Path::new(file);
                    if file.is_empty() || relative.is_absolute() || relative.has_root() {
                        return Err(CompileDiagnostic::at(
                            &path,
                            Some(line),
                            "IMPORT needs a relative path",
                        ));
                    }
                    let dependency = path
                        .parent()
                        .ok_or_else(|| {
                            CompileDiagnostic::at(&path, Some(line), "missing parent directory")
                        })?
                        .join(relative);

                    self.load(&dependency, true).map_err(|error| {
                        // I/O and circular import errors without a physical line
                        // point to the IMPORT statement which caused them.
                        if error.line.is_none() {
                            CompileDiagnostic::at(&path, Some(line), error.to_string())
                        } else {
                            error
                        }
                    })?;
                    body.push((line, ""));
                }
                [Token::Import, ..] => {
                    return Err(CompileDiagnostic::at(
                        &path,
                        Some(line),
                        "IMPORT must precede code",
                    ));
                }
                [Token::Eof] => body.push((line, raw)),
                _ => {
                    let is_module = matches!(
                        tokens.as_slice(),
                        [Token::Module, Token::Ident(_), Token::Eof]
                    );
                    let is_end =
                        matches!(tokens.as_slice(), [Token::End, Token::Module, Token::Eof]);
                    if !seen_code {
                        starts_module = is_module;
                    }
                    seen_code = true;
                    ends_module = is_end;
                    module_count += is_module as usize;
                    end_count += is_end as usize;
                    body.push((line, raw));
                }
            }
        }

        if imported && !(starts_module && ends_module && module_count == 1 && end_count == 1) {
            return Err(CompileDiagnostic::at(
                &path,
                None,
                "imported file must contain exactly one MODULE ... END MODULE",
            ));
        }

        for (line, raw) in body {
            self.source.push_str(raw);
            self.source.push('\n');
            self.origins.push((path.clone(), line));
        }

        self.active.pop();
        self.loaded.insert(path);
        Ok(())
    }

    fn diagnostic(&self, error: String) -> CompileDiagnostic {
        if let Some((number, message)) =
            error.strip_prefix("line ").and_then(|s| s.split_once(": "))
        {
            if let Ok(line) = number.parse::<usize>() {
                if let Some((file, physical)) =
                    line.checked_sub(1).and_then(|n| self.origins.get(n))
                {
                    return CompileDiagnostic::at(file, Some(*physical), message);
                }
            }
        }
        CompileDiagnostic::global(error)
    }
}

pub fn compile_file_diagnostic(path: impl AsRef<Path>) -> Result<Chunk, CompileDiagnostic> {
    let mut loader = Loader::default();
    loader.load(path.as_ref(), false)?;
    let mut chunk = compile(&loader.source).map_err(|error| loader.diagnostic(error))?;
    chunk.debug_origins = loader.origins;
    Ok(chunk)
}

// Compatibility with CLI and all previous code.
pub fn compile_file(path: impl AsRef<Path>) -> Result<Chunk, String> {
    compile_file_diagnostic(path).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_flattened_lines_to_imported_file() {
        let mut loader = Loader::default();
        loader.origins = vec![
            (PathBuf::from("dep.bas"), 5),
            (PathBuf::from("main.bas"), 2),
        ];
        let error = loader.diagnostic("line 1: bad expression".into());
        assert_eq!(error.file, Some(PathBuf::from("dep.bas")));
        assert_eq!(error.line, Some(5));
        assert_eq!(error.message, "bad expression");
    }

    #[test]
    fn absent_location_is_not_invented() {
        let error = Loader::default().diagnostic("Unclosed block".into());
        assert_eq!(error.file, None);
        assert_eq!(error.line, None);
        assert_eq!(error.to_string(), "Unclosed block");
    }

    #[test]
    fn actual_import_diagnostic_has_physical_line() {
        let root = std::env::temp_dir().join(format!(
            "bwvm-diag-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let entry = root.join("main.bas");
        let dep = root.join("broken.bas");
        std::fs::write(&entry, "Import \"broken.bas\"\nPrint 1\n").unwrap();
        std::fs::write(
            &dep,
            "Module Broken\nSub Bad()\nDim x As Integer =\nEnd Sub\nEnd Module\n",
        )
        .unwrap();
        let canonical = dep.canonicalize().unwrap();
        let error = compile_file_diagnostic(&entry).err();
        std::fs::remove_dir_all(&root).unwrap();
        let error = error.expect("compile should fail");
        assert_eq!(error.file, Some(canonical));
        assert_eq!(error.line, Some(3));
    }

    #[test]
    fn missing_import_points_to_import_statement() {
        let root = std::env::temp_dir().join(format!(
            "bwvm-missing-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let entry = root.join("main.bas");
        std::fs::write(&entry, "Import \"missing.bas\"\n").unwrap();
        let canonical = entry.canonicalize().unwrap();
        let error = compile_file_diagnostic(&entry).err();
        std::fs::remove_dir_all(&root).unwrap();
        let error = error.expect("compile should fail");
        assert_eq!(error.file, Some(canonical));
        assert_eq!(error.line, Some(1));
        assert!(error.message.contains("missing.bas"));
    }
}
