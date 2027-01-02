use super::{file_number, FileTable};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

// Each test creates its own directory, so parallel tests never share files.
static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        loop {
            let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("basic-winvm-fileio-{}-{id}", std::process::id()));

            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("Cannot create test directory: {error}"),
            }
        }
    }

    fn path(&self, name: &str) -> String {
        self.0
            .join(name)
            .to_str()
            .expect("UTF-8 test path")
            .to_owned()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn file_number_bounds() {
    assert_eq!(file_number(1.0), Ok(1));
    assert_eq!(file_number(255.0), Ok(255));

    for n in [0.0, -1.0, 256.0, 1.5, f64::NAN, f64::INFINITY] {
        assert_eq!(file_number(n), Err("Bad file number".into()));
    }
}

#[test]
fn output_columns_and_append() {
    let dir = TempDir::new();
    let path = dir.path("output.txt");
    let mut files = FileTable::default();

    files.open(&path, 1, 1).unwrap();
    files.write_text(1, "A\t").unwrap();
    assert_eq!(files.column(1), Ok(8));
    files.print_zone(1).unwrap();
    assert_eq!(files.column(1), Ok(14));
    files.newline(1).unwrap();
    assert_eq!(files.column(1), Ok(0));
    files.close(1).unwrap();

    files.open(&path, 1, 2).unwrap();
    files.write_text(1, "tail").unwrap();
    files.close(1).unwrap();

    assert_eq!(fs::read_to_string(&path).unwrap(), "A\t      \r\ntail");
}

#[test]
fn input_lines_and_fields() {
    let dir = TempDir::new();
    let path = dir.path("input.txt");
    fs::write(&path, "first\r\n  \"a,b\", \"x\"\"y\", 42 \r\n").unwrap();
    let mut files = FileTable::default();

    files.open(&path, 1, 0).unwrap();
    assert_eq!(files.eof(1), Ok(false));
    assert_eq!(files.read_line(1), Ok("first".into()));
    assert_eq!(files.read_field(1), Ok("a,b".into()));
    assert_eq!(files.read_field(1), Ok("x\"y".into()));
    assert_eq!(files.read_field(1), Ok("42".into()));
    assert_eq!(files.eof(1), Ok(true));
    assert_eq!(files.read_line(1), Err("Input past end".into()));
    files.close_all().unwrap();
}

#[test]
fn length_and_record_position() {
    let dir = TempDir::new();
    let path = dir.path("records.txt");
    let mut files = FileTable::default();
    let line = "x".repeat(128);

    files.open(&path, 1, 1).unwrap();
    files.write_text(1, &format!("{line}\nend")).unwrap();
    assert_eq!(files.lof(1), Ok(132));
    assert_eq!(files.loc(1), Ok(1));
    files.close(1).unwrap();

    files.open(&path, 1, 0).unwrap();
    assert_eq!(files.lof(1), Ok(132));
    assert_eq!(files.loc(1), Ok(0));
    assert_eq!(files.read_line(1), Ok(line));
    assert_eq!(files.loc(1), Ok(1));
    files.close(1).unwrap();
}

#[test]
fn lifecycle_and_modes() {
    let dir = TempDir::new();
    let first = dir.path("first.txt");
    let second = dir.path("second.txt");
    let mut files = FileTable::default();

    assert_eq!(files.open(&first, 1, 99), Err("Bad file mode".into()));
    files.open(&first, 1, 1).unwrap();
    assert_eq!(files.open(&second, 1, 1), Err("File already open".into()));
    assert_eq!(files.open(&first, 2, 0), Err("File already open".into()));
    assert_eq!(files.read_line(1), Err("Bad file mode".into()));
    files.open(&second, 2, 1).unwrap();
    files.write_text(1, "first").unwrap();
    files.write_text(2, "second").unwrap();
    files.close_all().unwrap();
    assert_eq!(fs::read_to_string(&first).unwrap(), "first");
    assert_eq!(fs::read_to_string(&second).unwrap(), "second");
    assert_eq!(files.close(1), Err("Bad file number".into()));
}

#[test]
fn filesystem_operations() {
    let dir = TempDir::new();
    let original = dir.path("ONE.TXT");
    let destination = dir.path("renamed.txt");
    fs::write(&original, "data").unwrap();
    fs::write(dir.path("note.md"), "").unwrap();
    fs::create_dir(dir.path("subdir")).unwrap();
    let mut files = FileTable::default();

    assert_eq!(
        files.list_files(&dir.path("*.txt")),
        Ok(vec!["ONE.TXT".into()])
    );
    assert_eq!(
        files.list_files(&dir.path("*.*")),
        Ok(vec!["ONE.TXT".into(), "note.md".into(), "subdir/".into()])
    );
    files.open(&original, 1, 0).unwrap();
    assert_eq!(files.kill(&original), Err("File already open".into()));
    assert_eq!(
        files.rename(&original, &destination),
        Err("File already open".into())
    );
    files.close(1).unwrap();
    assert_eq!(
        files.rename(&original, &dir.path("note.md")),
        Err("File already exists".into())
    );
    files.rename(&original, &destination).unwrap();
    assert_eq!(fs::read_to_string(&destination).unwrap(), "data");
    files.kill(&destination).unwrap();
    assert!(!std::path::Path::new(&destination).exists());
}
