use super::Editor;

impl Editor {
    pub fn insert(&mut self, line: u32, source: &str) {
        if source.trim().is_empty() {
            self.lines.remove(&line);
        } else {
            self.lines.insert(line, source.to_string());
        }
    }

    pub fn delete(&mut self, start: u32, end: u32) {
        self.lines.retain(|&line, _| { line < start || line > end });
    }

    pub fn source(&self) -> String {
        self.lines
            .iter()
            .map(|(line, source)| { format!("{line} {source}\n") })
            .collect()
    }
}
