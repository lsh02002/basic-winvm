use super::{ compile, Chunk };
use crate::scanner::{ scan, Token };
use std::collections::HashSet;
use std::path::{ Path, PathBuf };

#[derive(Default)]
struct Loader {
    loaded: HashSet<PathBuf>,
    active: Vec<PathBuf>,
    source: String,
    origins: Vec<(PathBuf, usize)>,
}

impl Loader {
    fn load(&mut self, path: &Path, imported: bool) -> Result<(), String> {
        let path = path.canonicalize().map_err(|e| format!("{}: {e}", path.display()))?;

        // 순환 참조 방지
        if self.active.contains(&path) {
            return Err(format!("circular IMPORT: {}", path.display()));
        }

        // 중복 Import 방지
        if self.loaded.contains(&path) {
            return Ok(());
        }

        if self.active.len() >= 64 {
            return Err("IMPORT nesting limit exceeded".into());
        }

        self.active.push(path.clone());

        let source = std::fs
            ::read_to_string(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;

        let mut body = Vec::new();

        let mut seen_code = false;
        let mut starts_module = false;
        let mut ends_module = false;
        let mut module_count = 0;
        let mut end_count = 0;

        for (index, raw) in source.lines().enumerate() {
            let line = index + 1;

            let tokens = scan(raw.trim_start_matches('\u{feff}').trim()).map_err(|e| {
                format!("{}:{line}: {e}", path.display())
            })?;

            match tokens.as_slice() {
                [Token::Import, Token::StringLit(file), Token::Eof] if !seen_code => {
                    let relative = Path::new(file);

                    if file.is_empty() || relative.is_absolute() || relative.has_root() {
                        return Err(
                            format!("{}:{line}: IMPORT needs a relative path", path.display())
                        );
                    }

                    let dependency = path
                        .parent()
                        .ok_or("missing parent directory")?
                        .join(relative);

                    self.load(&dependency, true)?;

                    body.push((line, ""));
                }

                [Token::Import, ..] => {
                    return Err(format!("{}:{line}: IMPORT must precede code", path.display()));
                }

                [Token::Eof] => {
                    body.push((line, raw));
                }

                _ => {
                    let is_module = matches!(tokens.as_slice(), [
                        Token::Module,
                        Token::Ident(_),
                        Token::Eof,
                    ]);

                    let is_end = matches!(tokens.as_slice(), [
                        Token::End,
                        Token::Module,
                        Token::Eof,
                    ]);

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
            return Err(
                format!(
                    "{}: imported file must contain exactly one MODULE ... END MODULE",
                    path.display()
                )
            );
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

    fn diagnostic(&self, error: String) -> String {
        if
            let Some((number, message)) = error
                .strip_prefix("line ")
                .and_then(|s| s.split_once(": "))
        {
            if let Ok(line) = number.parse::<usize>() {
                if
                    let Some((file, physical)) = line
                        .checked_sub(1)
                        .and_then(|n| self.origins.get(n))
                {
                    return format!("{}:{physical}: {message}", file.display());
                }
            }
        }

        error
    }
}

pub fn compile_file(path: impl AsRef<Path>) -> Result<Chunk, String> {
    let mut loader = Loader::default();

    loader.load(path.as_ref(), false)?;

    compile(&loader.source).map_err(|error| loader.diagnostic(error))
}
