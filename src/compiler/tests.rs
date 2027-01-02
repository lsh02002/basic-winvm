use super::{compile, compile_file, compile_legacy, Chunk};
use crate::vm::Vm;
use std::io::Cursor;

fn execute(chunk: &Chunk) -> String {
    chunk.disassemble().expect("disassemble bytecode");
    let mut input = Cursor::new(Vec::<u8>::new());
    let mut output = Vec::new();
    Vm::new(chunk)
        .run_with_input(&mut input, &mut output)
        .expect("execute BASIC");
    String::from_utf8(output)
        .expect("UTF-8 output")
        .replace('\r', "")
}

#[test]
fn legacy_expression_and_line_order() {
    let chunk = compile_legacy("20 PRINT X\n10 X = 2 + 3 * 4\n").expect("compile legacy");
    assert_eq!(execute(&chunk), "14\n");
}

#[test]
fn modern_lexical_scope_and_function() {
    let chunk = compile(
        r#"
Dim x As Integer = 3
Block
    Dim x As Integer = 7
    Print x
End Block
Print Twice(x)

Function Twice(n As Integer) As Integer
    Return n * 2
End Function
"#,
    )
    .expect("compile modern");
    assert_eq!(execute(&chunk), "7\n6\n");
}

#[test]
fn module_and_record_access() {
    let chunk = compile(
        r#"
Module Geometry
    Struct Point
        X As Integer
        Y As Integer
    End Struct

    Function Sum(p As Point) As Integer
        Return p.X + p.Y
    End Function
End Module

Dim p As Geometry.Point
p.X = 10
p.Y = 20
Print Geometry.Sum(p)
"#,
    )
    .expect("compile module");
    assert_eq!(execute(&chunk), "30\n");
}

#[test]
fn relative_import_and_duplicate_loading() {
    let root = std::env::temp_dir().join(format!(
        "basic-winvm-refactor-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let library = root.join("math.bas");
    let main = root.join("main.bas");
    std::fs::write(
        &library,
        r#"
Module MathUtil
    Function Add(a As Integer, b As Integer) As Integer
        Return a + b
    End Function
End Module
"#,
    )
    .unwrap();
    std::fs::write(
        &main,
        r#"
Import "math.bas"
Import "./math.bas"
Print MathUtil.Add(3, 4)
"#,
    )
    .unwrap();
    let compiled = compile_file(&main);
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(execute(&compiled.expect("compile imported modules")), "7\n");
}

#[test]
fn class_function_method() {
    let chunk = compile(
        r#"
Class Counter
    Function GetValue() As Integer
        Return 25
    End Function
End Class

Dim c As Counter = New Counter()
Print c.GetValue()
"#,
    )
    .expect("compile class");

    assert_eq!(execute(&chunk), "25\n");
}

#[test]
fn exception_throw_catch_finally() {
    let chunk = compile(
        r#"
Try
    Throw "Test error"
Catch message As String
    Print message
Finally
    Print "Cleanup"
End Try
"#,
    )
    .expect("compile exception");

    assert_eq!(execute(&chunk), "Test error\nCleanup\n");
}

#[test]
fn modern_list_operations() {
    let chunk = compile(
        r#"
Dim items As List = New List()

Call items.Add("Apple")
Call items.Add("Banana")

Print items.Count()
Print items.Get(0)
Print items.Contains("Banana")

Call items.Remove(0)

Print items.Count()
"#,
    )
    .unwrap();

    assert_eq!(execute(&chunk), "2\nApple\nTrue\n1\n");
}

#[test]
fn modern_dictionary_operations() {
    let chunk = compile(
        r#"
Dim products As Dictionary = New Dictionary()

Call products.Add("Apple", 1000)
Call products.Set("Banana", 2000)

Print products.Count()
Print products.Get("Apple")
Print products.ContainsKey("Banana")

Call products.Remove("Apple")

Print products.Count()
"#,
    )
    .unwrap();

    assert_eq!(execute(&chunk), "2\n1000\nTrue\n1\n");
}

#[test]
fn modern_collection_reference() {
    let chunk = compile(
        r#"
Dim items As List = New List()
Dim other As List = items

Call other.Add(100)

Print items.Count()
Print items.Get(0)
"#,
    )
    .unwrap();

    assert_eq!(execute(&chunk), "1\n100\n");
}

#[test]
fn modern_collection_exception() {
    let chunk = compile(
        r#"
Dim items As List = New List()

Try
    Print items.Get(100)
Catch message As String
    Print message
Finally
    Print "Finished"
End Try
"#,
    )
    .unwrap();

    assert_eq!(execute(&chunk), "List index out of range\nFinished\n");
}

#[test]
fn legacy_list_compatibility() {
    assert!(compile_legacy("10 LIST\n20 END\n").is_ok());
}

#[test]
fn modern_multi_window_commands() {
    let source = r#"
GuiWindowOpen(1, "Main", 500, 400)
GuiWindowOpen(2, "Customer", 400, 300)

GuiWindowSelect(1)
GuiWindowSetTitle(1, "New Title")
GuiWindowMove(1, 100, 100, 500, 400)

Print GuiWindowCount()
Print GuiCurrentWindow()
Print GuiWindowIsOpen(2)
Print GuiWindowFocus(1)

GuiWindowVisible(2, False)
GuiWindowVisible(2, True)

GuiWindowClose(2)
GuiWindowCloseAll()
"#;

    let chunk = compile(source).unwrap();

    assert!(chunk.disassemble().is_ok());
}

#[test]
fn modern_multi_window_invalid_arguments() {
    assert!(compile("GuiWindowOpen(1, \"Main\")").is_err());

    assert!(compile("Print GuiWindowCount(1)").is_err());
}

#[test]
fn modern_task_status() {
    let chunk = compile(
        r#"
Dim work As Task = Worker()

Print TaskIsDone(work)
Print TaskStatus(work)

Print Await work

Print TaskIsDone(work)
Print TaskStatus(work)
Print TaskHasFailed(work)

Async Function Worker() As Integer
    Await Delay(1)
    Return 42
End Function
"#,
    )
    .unwrap();

    assert_eq!(
        execute(&chunk),
        "False\nPending\n42\nTrue\nFinished\nFalse\n"
    );
}

#[test]
fn modern_layout_compiles() {
    let chunk = compile(
        r#"
GuiWindowOpen(1, "Layout", 500, 400)

GuiAddControl("Button", 1, "OK", 10, 10, 80, 30)

GuiControlAnchor(1, "Right,Bottom")
GuiControlDock(1, "Bottom")
GuiControlMove(1, 10, 10, 80, 30)

GuiControlSetEnabled(1, True)
GuiControlSetVisible(1, True)

Print GuiControlWidth(1)
Print GuiClientHeight()

GuiLayoutRefresh()
"#,
    )
    .unwrap();

    assert!(chunk.disassemble().is_ok());
}

#[test]
fn modern_container_gui_compiles() {
    let chunk = compile(include_str!("../../examples/modern/containers.bas")).unwrap();

    assert!(chunk.disassemble().is_ok());
}

#[test]
fn modern_designer_gui_compiles() {
    let chunk = compile(include_str!("../../examples/modern/designer.bas")).unwrap();

    assert!(chunk.disassemble().is_ok());
}

#[test]
fn modern_form_designer_compiles() {
    let chunk = compile(include_str!("../../examples/modern/form_designer.bas")).unwrap();

    assert!(chunk.disassemble().is_ok());
}

#[test]
fn modern_form_designer_v2_compiles() {
    let chunk = compile(include_str!("../../examples/modern/form_designer_v2.bas")).unwrap();

    assert!(chunk.disassemble().is_ok());
}

#[test]
fn intellisense_commands_compile() {
    let source = r#"
Dim sources As List = New List()
Dim items As List = New List()
Dim hint As String = GuiEditorSuggest(3, sources, items, True)
GuiEditorOutline(3, items)
GuiEditorComplete(3, "Print", "snapshot")
"#;
    assert!(compile(source).is_ok());
}

#[test]
fn modern_form_designer_v6_compiles() {
    let chunk = compile(include_str!("../../examples/modern/form_designer_v6.bas")).unwrap();
    assert!(chunk.disassemble().is_ok());
}

#[test]
fn studio_debugger_commands_compile() {
    let source = r#"
Dim breaks As List = New List()
Dim rows As List = New List()
StudioDebugStart("main.bas", breaks)
StudioDebugCommand("continue")
Dim changed As Boolean = StudioDebugPoll(rows)
Dim lineNo As Double = GuiEditorCurrentLine(3)
StudioDebugStop()
"#;
    assert!(compile(source).is_ok());
}
#[test]
fn modern_form_designer_v7_compiles() {
    let chunk = compile(include_str!("../../examples/modern/form_designer_v7.bas")).unwrap();
    assert!(chunk.disassemble().is_ok());
}

#[test]
fn reusable_component_commands_compile() {
    let source = r#"
Dim rows As List = New List()
GuiComponentDefine("Card", 300, 180)
GuiComponentAdd("Card", 0, 1, "Submit", "Button", "OK", 10, 10, 80, 30)
GuiComponentLayout("Card", "Submit", "Anchor", "Right,Bottom")
GuiComponentOptions("Card", "Submit", True, True)
GuiComponentDescribe("Card", rows)
Dim controlId As Integer = GuiComponentId("Card", 100, "Submit")
Dim w As Integer = GuiComponentWidth("Card")
Dim h As Integer = GuiComponentHeight("Card")
GuiComponentDrop("Card")
"#;
    assert!(compile(source).is_ok());
}

#[test]
fn modern_form_designer_v8_compiles() {
    let chunk = compile(include_str!("../../examples/modern/form_designer_v8.bas")).unwrap();
    assert!(chunk.disassemble().is_ok());
}

#[test]
fn reusable_component_examples_compile() {
    for source in [
        include_str!("../../examples/modern/components_reuse.bas"),
        include_str!("../../examples/modern/components_define.bas"),
    ] {
        let chunk = compile(source).unwrap();
        assert!(chunk.disassemble().is_ok());
    }
}
