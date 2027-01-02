use super::arguments::{parse_range, parse_renum_args};
use super::repl::run_repl;
use super::Editor;
use std::io::Cursor;

fn transcript(script: &str) -> String {
    let mut input = Cursor::new(script.as_bytes());
    let mut output = Vec::new();

    run_repl(false, &mut input, &mut output).unwrap();
    String::from_utf8(output).unwrap()
}

#[test]
fn insert_delete_and_source_order() {
    let mut editor = Editor::default();

    editor.insert(30, "END");
    editor.insert(10, "PRINT 1");
    editor.insert(20, "PRINT 2");
    editor.insert(10, "PRINT 3");

    assert_eq!(editor.source(), "10 PRINT 3\n20 PRINT 2\n30 END\n");

    editor.insert(20, "   ");
    editor.delete(10, 10);
    assert_eq!(editor.source(), "30 END\n");
    editor.delete(0, u32::MAX);
    assert_eq!(editor.source(), "");
}

#[test]
fn range_arguments() {
    assert_eq!(parse_range("20"), Ok((20, 20)));
    assert_eq!(parse_range("10 - 30"), Ok((10, 30)));
    assert_eq!(parse_range("-20"), Ok((0, 20)));
    assert_eq!(parse_range("20-"), Ok((20, u32::MAX)));
    assert_eq!(parse_range("-"), Err("expected line number".into()));
    assert_eq!(parse_range("30-10"), Err("invalid line range".into()));
    assert_eq!(parse_range("abc"), Err("invalid line number".into()));
}

#[test]
fn renum_arguments() {
    assert_eq!(parse_renum_args(""), Ok((10, 0, 10)));
    assert_eq!(parse_renum_args("100,,20"), Ok((100, 0, 20)));
    assert_eq!(parse_renum_args(",20,"), Ok((10, 20, 10)));
    assert_eq!(
        parse_renum_args("10,20,30,40"),
        Err("invalid RENUM arguments".into())
    );
    assert_eq!(parse_renum_args("x"), Err("invalid RENUM number".into()));
}

#[test]
fn renum_updates_jump_targets_and_preserves_comments() {
    let mut editor = Editor::default();

    editor.insert(10, "ON X GOTO 20,30");
    editor.insert(20, "IF X THEN 30");
    editor.insert(30, "PRINT \"GOTO 10\" ' GOTO 10");
    editor.insert(40, "REM GOTO 10");
    editor.insert(50, "ON ERROR GOTO 0");
    editor.insert(60, "RESUME 0");
    editor.insert(70, "ON KEY(1) GOSUB 0");

    editor.renum(100, 0, 10).unwrap();

    assert_eq!(
        editor.source(),
        concat!(
            "100 ON X GOTO 110,120\n",
            "110 IF X THEN 120\n",
            "120 PRINT \"GOTO 10\" ' GOTO 10\n",
            "130 REM GOTO 10\n",
            "140 ON ERROR GOTO 0\n",
            "150 RESUME 0\n",
            "160 ON KEY(1) GOSUB 0\n",
        )
    );
}

#[test]
fn partial_renum_and_atomic_errors() {
    let mut editor = Editor::default();
    editor.insert(10, "GOTO 20");
    editor.insert(20, "END");
    let original = editor.source();

    assert_eq!(
        editor.renum(5, 20, 10),
        Err("RENUM changes line order".into())
    );
    assert_eq!(
        editor.renum(65530, 20, 10),
        Err("line number out of range".into())
    );
    assert_eq!(
        editor.renum(100, 20, 0),
        Err("RENUM step must not be zero".into())
    );
    assert_eq!(editor.source(), original);

    editor.renum(100, 20, 10).unwrap();
    assert_eq!(editor.source(), "10 GOTO 100\n100 END\n");

    editor.insert(10, "GOTO 999");
    let before = editor.source();
    assert_eq!(
        editor.renum(1000, 0, 10),
        Err("line 10: undefined line 999".into())
    );
    assert_eq!(editor.source(), before);
}

#[test]
fn repl_editing_and_unknown_command() {
    let output = transcript("20 PRINT 2\n10 PRINT 1\nLIST\nDELETE 10\nLIST\nUNKNOWN\nQUIT\n");

    assert_eq!(
        output,
        concat!(
            "Ok\nOk\nOk\n10 PRINT 1\n20 PRINT 2\n",
            "Ok\nOk\n20 PRINT 2\n",
            "Ok\nError: unknown command\nOk\n",
        )
    );
}

#[test]
fn repl_runs_numbered_program_and_resumes_after_stop() {
    let output = transcript(concat!(
        "10 PRINT \"BEFORE\"\n",
        "20 STOP\n",
        "30 PRINT \"AFTER\"\n",
        "40 END\n",
        "RUN\nCONT\nCONT\nQUIT\n",
    ));

    assert!(output.contains("BEFORE"), "{output}");
    assert!(output.contains("Break in 20"), "{output}");
    assert!(output.contains("AFTER"), "{output}");
    assert_eq!(
        output.matches("Error: Can't continue").count(),
        1,
        "{output}"
    );
    assert_eq!(output.matches("Error:").count(), 1, "{output}");
}

#[test]
fn repl_editing_invalidates_suspended_program() {
    let output = transcript("10 STOP\n20 END\nRUN\n20 PRINT 99\nCONT\nQUIT\n");
    assert!(output.contains("Break in 10"), "{output}");
    assert!(output.contains("Error: Can't continue"), "{output}");
}

#[test]
fn repl_program_system_exits_session() {
    let output = transcript("10 SYSTEM\nRUN\n10 PRINT 999\nLIST\nQUIT\n");
    assert_eq!(output, "Ok\nOk\n");
}
