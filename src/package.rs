// Standalone Windows executable packaging. The PE runtime is copied, not linked.
use crate::{
    chunk::{decode_program, encode_program, Chunk, MAX_PROGRAM},
    compiler,
};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
};

const MAGIC: &[u8; 16] = b"BWVM_EXE_PAYLOAD";
const FOOTER: usize = 32;
const LIMIT: usize = MAX_PROGRAM + 4096;
const RUNTIME_LIMIT: u64 = 128 * 1024 * 1024;

#[derive(Default)]
pub struct BuildOptions {
    pub gui: bool,
    pub legacy: bool,
    pub force: bool,
    pub name: String,
    pub version: String,
    pub assets: Vec<(PathBuf, PathBuf)>,
}
pub struct Package {
    pub name: String,
    pub version: String,
    pub gui: bool,
    pub chunk: Chunk,
}
fn checksum(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}
fn ioerr(e: std::io::Error) -> String {
    e.to_string()
}
fn u16_at(b: &[u8], p: usize) -> Result<u16, String> {
    Ok(u16::from_le_bytes(
        b.get(p..p + 2)
            .ok_or("Truncated PE or package")?
            .try_into()
            .unwrap(),
    ))
}
fn u32_at(b: &[u8], p: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        b.get(p..p + 4).ok_or("Truncated PE")?.try_into().unwrap(),
    ))
}
fn optional_header(b: &[u8]) -> Result<(usize, usize, usize), String> {
    if b.get(..2) != Some(b"MZ") {
        return Err("Build requires a Windows PE runtime".into());
    }
    let p = u32_at(b, 0x3c)? as usize;
    if p > b.len().saturating_sub(24) || b.get(p..p + 4) != Some(b"PE\0\0") {
        return Err("Invalid PE signature".into());
    }
    let len = u16_at(b, p + 20)? as usize;
    let opt = p + 24;
    if len < 70 || opt + len > b.len() {
        return Err("Invalid PE optional header".into());
    }
    let dirs = match u16_at(b, opt)? {
        0x10b => 96,
        0x20b => 112,
        _ => return Err("Unsupported PE format".into()),
    };
    if len < dirs {
        return Err("Truncated PE data directories".into());
    }
    Ok((opt, len, dirs))
}
fn patch_pe(b: &mut [u8], gui: bool) -> Result<(), String> {
    let (opt, len, dirs) = optional_header(b)?;
    if u32_at(b, opt + dirs - 4)? > 4 {
        if len < dirs + 40 {
            return Err("Truncated certificate directory".into());
        }
        if u32_at(b, opt + dirs + 32)? != 0 || u32_at(b, opt + dirs + 36)? != 0 {
            return Err("Use an unsigned runtime to build an EXE".into());
        }
    }
    let subsystem: u16 = if gui { 2 } else { 3 };
    b[opt + 68..opt + 70].copy_from_slice(&subsystem.to_le_bytes());
    b[opt + 64..opt + 68].fill(0);
    Ok(())
}
fn payload(chunk: &Chunk, gui: bool, name: &str, version: &str) -> Result<Vec<u8>, String> {
    let mut data = b"BWPK\x01\x00".to_vec();
    data.push(u8::from(gui));
    for value in [name, version] {
        if value.len() > 1024 {
            return Err("Package metadata too long".into());
        }
        data.extend_from_slice(&(value.len() as u16).to_le_bytes());
        data.extend_from_slice(value.as_bytes());
    }
    data.extend_from_slice(&encode_program(chunk)?);
    Ok(data)
}
fn append_payload(out: &mut Vec<u8>, data: &[u8]) {
    out.extend_from_slice(data);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(data.len() as u64).to_le_bytes());
    out.extend_from_slice(&checksum(data).to_le_bytes());
}
pub fn read_package(path: &Path) -> Result<Option<Package>, String> {
    let mut file = File::open(path).map_err(ioerr)?;
    let size = file.metadata().map_err(ioerr)?.len();
    if size < FOOTER as u64 {
        return Ok(None);
    }
    file.seek(SeekFrom::End(-(FOOTER as i64))).map_err(ioerr)?;
    let mut footer = [0u8; FOOTER];
    file.read_exact(&mut footer).map_err(ioerr)?;
    if &footer[..16] != MAGIC {
        return Ok(None);
    }
    let n = u64::from_le_bytes(footer[16..24].try_into().unwrap());
    if n > LIMIT as u64 || n > size - FOOTER as u64 {
        return Err("Invalid EXE payload length".into());
    }
    let hash = u64::from_le_bytes(footer[24..32].try_into().unwrap());
    file.seek(SeekFrom::Start(size - FOOTER as u64 - n))
        .map_err(ioerr)?;
    let mut data = vec![0; n as usize];
    file.read_exact(&mut data).map_err(ioerr)?;
    if checksum(&data) != hash {
        return Err("EXE payload integrity check failed".into());
    }
    if data.get(..6) != Some(b"BWPK\x01\x00") {
        return Err("Unsupported EXE package format".into());
    }
    let gui = match data.get(6) {
        Some(0) => false,
        Some(1) => true,
        _ => return Err("Invalid EXE mode".into()),
    };
    let mut pos = 7;
    let mut read_text = || -> Result<String, String> {
        let n = u16_at(&data, pos)? as usize;
        pos += 2;
        if n > 1024 {
            return Err("Invalid package metadata length".into());
        }
        let s = std::str::from_utf8(data.get(pos..pos + n).ok_or("Truncated package metadata")?)
            .map_err(|e| e.to_string())?
            .to_owned();
        pos += n;
        Ok(s)
    };
    let name = read_text()?;
    let version = read_text()?;
    let chunk = decode_program(data.get(pos..).ok_or("Missing bytecode")?)?;
    Ok(Some(Package {
        name,
        version,
        gui,
        chunk,
    }))
}
pub fn inspect(path: &Path) -> Result<String, String> {
    let p = read_package(path)?.ok_or("Not a Basic-WinVM packaged executable")?;
    Ok(format!("{} {}\nMode: {} / {}\nBytecode version: {}\nCode: {} bytes\nProcedures: {}\nEXE size: {} bytes",
        p.name, p.version, if p.gui {"GUI"} else {"Console"},
        if p.chunk.modern {"Modern"} else {"Legacy"}, p.chunk.format_version as u16,
        p.chunk.code.len(), p.chunk.functions.len(), fs::metadata(path).map_err(ioerr)?.len()))
}
fn safe_relative(path: &Path) -> Result<(), String> {
    if path.as_os_str().is_empty() {
        return Err("Empty asset destination".into());
    }
    for component in path.components() {
        let Component::Normal(part) = component else {
            return Err("Asset destination must be a relative path without '..'".into());
        };
        let s = part.to_str().ok_or("Invalid asset path")?;
        if s.contains(':') || s.contains('\\') || s.ends_with('.') || s.ends_with(' ') {
            return Err("Invalid asset destination".into());
        }
        let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
        if ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
            || (stem.len() == 4
                && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.as_bytes()[3].is_ascii_digit())
        {
            return Err("Reserved Windows asset name".into());
        }
    }
    Ok(())
}
fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let f = File::open(path).map_err(ioerr)?;
    if !f.metadata().map_err(ioerr)?.is_file() {
        return Err("Expected a regular file".into());
    }
    let mut bytes = Vec::new();
    f.take(limit + 1).read_to_end(&mut bytes).map_err(ioerr)?;
    if bytes.len() as u64 > limit {
        return Err("File exceeds build size limit".into());
    }
    Ok(bytes)
}
pub fn build_current(source: &Path, output: &Path, options: &BuildOptions) -> Result<u64, String> {
    let runtime = std::env::current_exe().map_err(ioerr)?;
    if read_package(&runtime)?.is_some() {
        return Err("Cannot build from a packaged application".into());
    }
    if !output
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("exe"))
    {
        return Err("Output must have .exe extension".into());
    }
    let chunk = if options.legacy {
        compiler::compile_legacy(&fs::read_to_string(source).map_err(ioerr)?)?
    } else {
        compiler::compile_file(source)?
    };
    let name = if options.name.is_empty() {
        output
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Basic App")
    } else {
        &options.name
    };
    let version = if options.version.is_empty() {
        "1.0.0"
    } else {
        &options.version
    };
    let data = payload(&chunk, options.gui, name, version)?;
    let mut bytes = read_bounded(&runtime, RUNTIME_LIMIT)?;
    patch_pe(&mut bytes, options.gui)?;
    append_payload(&mut bytes, &data);
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(ioerr)?;
    let root = fs::canonicalize(parent).map_err(ioerr)?;
    let output = root.join(output.file_name().ok_or("Missing output filename")?);
    if output.exists() {
        let existing = fs::canonicalize(&output).map_err(ioerr)?;
        if existing == fs::canonicalize(&runtime).map_err(ioerr)?
            || existing == fs::canonicalize(source).map_err(ioerr)?
        {
            return Err("Cannot overwrite the running runtime or source file".into());
        }
        if !options.force {
            return Err("Output already exists; choose another name or use --force".into());
        }
        if !fs::symlink_metadata(&output)
            .map_err(ioerr)?
            .file_type()
            .is_file()
        {
            return Err("Output must be a regular file".into());
        }
    }
    if options.assets.len() > 64 {
        return Err("At most 64 deployment assets".into());
    }
    let mut files = Vec::new();
    let mut destinations = std::collections::HashSet::new();
    let mut total = 0usize;
    for (src, rel) in &options.assets {
        safe_relative(rel)?;
        let target = root.join(rel);
        let folder = target.parent().ok_or("Invalid asset path")?;
        // Check each existing ancestor before creating any missing directory.
        let mut current = root.clone();
        for part in rel.parent().unwrap_or(Path::new("")).components() {
            current.push(part.as_os_str());
            if current.exists()
                && !fs::canonicalize(&current)
                    .map_err(ioerr)?
                    .starts_with(&root)
            {
                return Err("Asset directory escapes the deployment folder".into());
            }
        }
        fs::create_dir_all(folder).map_err(ioerr)?;
        let canonical = fs::canonicalize(folder).map_err(ioerr)?;
        if !canonical.starts_with(&root) {
            return Err("Asset directory escapes the deployment folder".into());
        }
        let target = canonical.join(target.file_name().ok_or("Missing asset name")?);
        let key = target.to_string_lossy().to_lowercase();
        if key == output.to_string_lossy().to_lowercase() || !destinations.insert(key) {
            return Err("Duplicate deployment destination".into());
        }
        let data = read_bounded(src, 64 * 1024 * 1024)?;
        total += data.len();
        if total > 256 * 1024 * 1024 {
            return Err("Deployment assets exceed 256 MiB".into());
        }
        if target.exists() {
            if !fs::symlink_metadata(&target)
                .map_err(ioerr)?
                .file_type()
                .is_file()
                || read_bounded(&target, 64 * 1024 * 1024)? != data
            {
                return Err(format!(
                    "Asset already exists with different contents: {}",
                    target.display()
                ));
            }
        } else {
            files.push((target, data));
        }
    }
    // Never overwrite existing assets. Roll back only newly created files.
    let mut created = Vec::new();
    let result = (|| -> Result<(), String> {
        for (target, data) in files {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&target)
                .map_err(ioerr)?;
            created.push(target);
            file.write_all(&data).map_err(ioerr)?;
        }
        let mut temp = None;
        for i in 0..100 {
            let path = root.join(format!(".basic-winvm-build-{}-{i}.tmp", std::process::id()));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => {
                    temp = Some((path, file));
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(ioerr(e)),
            }
        }
        let (path, mut file) = temp.ok_or("Cannot create temporary executable")?;
        let saved = file.write_all(&bytes).and_then(|_| file.sync_all());
        drop(file);
        let result = saved.and_then(|_| {
            if options.force {
                fs::rename(&path, &output)
            } else {
                fs::hard_link(&path, &output)
            }
        });
        let _ = fs::remove_file(&path);
        result.map_err(ioerr)
    })();
    if let Err(error) = result {
        for path in created {
            let _ = fs::remove_file(path);
        }
        return Err(error);
    }
    Ok(bytes.len() as u64)
}

pub fn cli(args: &[std::ffi::OsString]) -> Result<(), String> {
    let mut it = args.iter();
    let command = it
        .next()
        .and_then(|a| a.to_str())
        .ok_or("Missing command")?;
    let input = PathBuf::from(it.next().ok_or("Missing source or executable path")?);
    if command == "inspect" {
        if it.next().is_some() {
            return Err("Usage: basic-winvm inspect app.exe".into());
        }
        println!("{}", inspect(&input)?);
        return Ok(());
    }
    let mut opt = BuildOptions::default();
    let mut output = None;
    while let Some(arg) = it.next() {
        match arg.to_str() {
            Some("-o" | "--output") => {
                output = Some(PathBuf::from(it.next().ok_or("Missing output path")?))
            }
            Some("--gui") => opt.gui = true,
            Some("--legacy") => opt.legacy = true,
            Some("--force") => opt.force = true,
            Some("--asset") => {
                let p = PathBuf::from(it.next().ok_or("Missing asset path")?);
                opt.assets.push((p.clone(), p));
            }
            Some("--asset-as") => {
                let src = PathBuf::from(it.next().ok_or("Missing asset source")?);
                let dest = PathBuf::from(it.next().ok_or("Missing relative asset destination")?);
                opt.assets.push((src, dest));
            }
            Some("--name") => {
                opt.name = it
                    .next()
                    .and_then(|s| s.to_str())
                    .ok_or("Missing name")?
                    .to_owned()
            }
            Some("--version") => {
                opt.version = it
                    .next()
                    .and_then(|s| s.to_str())
                    .ok_or("Missing version")?
                    .to_owned()
            }
            _ => return Err(format!("Unknown build option: {}", arg.to_string_lossy())),
        }
    }
    let output = output.ok_or(
        "Usage: basic-winvm build program.bas -o app.exe [--gui] [--legacy] [--asset path]",
    )?;
    let size = build_current(&input, &output, &opt)?;
    println!("Built {} ({size} bytes)", output.display());
    Ok(())
}

#[cfg(windows)]
pub fn show_gui_error(error: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let Some(path) = std::env::current_exe().ok() else {
        return;
    };
    let Ok(mut file) = File::open(path) else {
        return;
    };
    // Windows PE headers are normally near the beginning. Limit this read.
    let mut header = Vec::new();
    if (&mut file)
        .take(1024 * 1024)
        .read_to_end(&mut header)
        .is_err()
    {
        return;
    }
    let Ok((opt, _, _)) = optional_header(&header) else {
        return;
    };
    if u16_at(&header, opt + 68) != Ok(2) {
        return;
    }
    let message: Vec<u16> = error.encode_utf16().chain(Some(0)).collect();
    let title: Vec<u16> = "Basic-WinVM".encode_utf16().chain(Some(0)).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pe_subsystem_and_asset_paths() {
        let mut pe = vec![0u8; 512];
        pe[..2].copy_from_slice(b"MZ");
        pe[0x3c..0x40].copy_from_slice(&64u32.to_le_bytes());
        pe[64..68].copy_from_slice(b"PE\0\0");
        pe[84..86].copy_from_slice(&224u16.to_le_bytes());
        pe[88..90].copy_from_slice(&0x10bu16.to_le_bytes());
        patch_pe(&mut pe, true).unwrap();
        assert_eq!(u16_at(&pe, 88 + 68).unwrap(), 2);
        patch_pe(&mut pe, false).unwrap();
        assert_eq!(u16_at(&pe, 88 + 68).unwrap(), 3);
        assert!(safe_relative(Path::new("assets/a.png")).is_ok());
        assert!(safe_relative(Path::new("../a.png")).is_err());
        assert!(safe_relative(Path::new("CON.txt")).is_err());
    }
    #[test]
    fn packaged_image_checksum() {
        let c = compiler::compile("Print 42").unwrap();
        let data = payload(&c, false, "Test", "1.0").unwrap();
        let mut exe = vec![0; 64];
        append_payload(&mut exe, &data);
        assert_eq!(&exe[exe.len() - FOOTER..exe.len() - 16], MAGIC);
        assert_eq!(
            u64::from_le_bytes(exe[exe.len() - 8..].try_into().unwrap()),
            checksum(&data)
        );
    }
}
