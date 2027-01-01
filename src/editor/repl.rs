use std::io::{self, BufRead, Write};

use super::session::Session;

pub fn repl(dump: bool) -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    run_repl(dump, &mut stdin.lock(), &mut stdout.lock())
}

pub(super) fn run_repl(
    dump: bool,
    input: &mut impl BufRead,
    out: &mut impl Write,
) -> Result<(), String> {
    let mut session = Session::new(dump);

    loop {
        writeln!(out, "Ok").map_err(|e| e.to_string())?;

        out.flush().map_err(|e| e.to_string())?;

        let mut buffer = String::new();

        if input.read_line(&mut buffer).map_err(|e| e.to_string())? == 0 {
            break;
        }

        let line = buffer.trim();

        if line.is_empty() {
            continue;
        }

        let (head, args) = line.split_once(char::is_whitespace).unwrap_or((line, ""));

        let args = args.trim();

        // 행 번호가 있으면 프로그램에 저장
        if let Ok(number) = head.parse::<u32>() {
            session.insert_line(number, args);
            continue;
        }

        let command = head.to_ascii_uppercase();

        if command == "QUIT" || command == "SYSTEM" {
            break;
        }

        let result = session.execute(&command, args, input, out);

        if let Err(error) = result {
            writeln!(out, "Error: {error}").map_err(|e| e.to_string())?;
        }

        if session.exit_requested() {
            break;
        }
    }

    Ok(())
}
