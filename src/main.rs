use std::io::{ self, Read };
use basic_winvm::{ compiler::{ compile, compile_legacy, compile_file }, vm::Vm };

fn main() {
    if let Err(error) = run() {
        eprintln!("Error: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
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

            io
                ::stdin()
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
