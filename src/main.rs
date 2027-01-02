use basic_winvm::{
    compiler::{compile, compile_file, compile_legacy},
    vm::Vm,
};
use std::io::{self, Read};

fn main() {
    if let Err(error) = run() {
        eprintln!("Error: {error}");
        #[cfg(windows)]
        basic_winvm::package::show_gui_error(&error);
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if let Some(package) = basic_winvm::package::read_package(&exe)? {
        if let Some(parent) = exe.parent() {
            std::env::set_current_dir(parent).map_err(|e| e.to_string())?;
        }
        if package.gui {
            return Vm::new(&package.chunk)
                .run_with_input(&mut io::Cursor::new(Vec::<u8>::new()), &mut io::sink());
        }
        return Vm::new(&package.chunk).run(&mut io::stdout().lock());
    }
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args
        .first()
        .and_then(|s| s.to_str())
        .is_some_and(|s| matches!(s, "build" | "inspect"))
    {
        return basic_winvm::package::cli(&args);
    }
    if args
        .first()
        .is_some_and(|arg| arg.as_os_str() == std::ffi::OsStr::new("--debug-session"))
    {
        if args.len() != 3 {
            return Err("Invalid debug target arguments".into());
        }
        return basic_winvm::vm::run_debug_target(
            std::path::Path::new(&args[2]),
            std::path::Path::new(&args[1]),
        );
    }
    let mut legacy = false;
    let mut dump = false;
    let mut path = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--dump" => {
                dump = true;
            }
            "--legacy" => {
                legacy = true;
            }
            "--help" | "-h" => {
                println!(
                    "Usage: basic-vm [--dump] <file.bas|->\n  -       read program from stdin\n  --dump  disassemble bytecode to stderr before running"
                );
                return Ok(());
            }
            _ => {
                if path.replace(arg).is_some() {
                    return Err("Usage: basic-vm [--dump] <file.bas|->".into());
                }
            }
        }
    }
    let Some(path) = path else {
        return basic_winvm::editor::repl(dump);
    };

    let chunk = if path != "-" && !legacy {
        compile_file(&path)?
    } else {
        let source = if path == "-" {
            let mut source = String::new();

            io::stdin()
                .read_to_string(&mut source)
                .map_err(|e| e.to_string())?;

            source
        } else {
            std::fs::read_to_string(&path).map_err(|e| e.to_string())?
        };

        if legacy {
            compile_legacy(&source)?
        } else {
            compile(&source)?
        }
    };

    if dump {
        eprint!("{}", chunk.disassemble()?);
    }
    Vm::new(&chunk).run(&mut io::stdout().lock())
}
