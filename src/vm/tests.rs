use super::{Chunk, Op, Value, Vm, VmStatus};
use std::io::Cursor;

fn step(vm: &mut Vm) -> VmStatus {
    let mut input = Cursor::new(Vec::<u8>::new());
    let mut output = Vec::new();
    vm.step(&mut input, &mut output).expect("execute opcode")
}

#[test]
fn constant_and_arithmetic_dispatch() {
    let mut chunk = Chunk::default();
    let a = chunk.constant(6.0).unwrap();
    let b = chunk.constant(7.0).unwrap();
    chunk.emit_arg(Op::Constant, a, 1);
    chunk.emit_arg(Op::Constant, b, 1);
    chunk.emit(Op::Mul, 1);
    chunk.emit(Op::Halt, 2);

    let mut vm = Vm::new(&chunk);
    assert_eq!(step(&mut vm), VmStatus::Running);
    assert_eq!(vm.ip, 5);
    assert_eq!(vm.stack, vec![Value::Number(6.0)]);
    assert_eq!(step(&mut vm), VmStatus::Running);
    assert_eq!(vm.ip, 10);
    assert_eq!(step(&mut vm), VmStatus::Running);
    assert_eq!(vm.stack, vec![Value::Number(42.0)]);
    assert_eq!(step(&mut vm), VmStatus::Halted);
}

#[test]
fn comparisons_preserve_legacy_and_modern_types() {
    for modern in [false, true] {
        let mut chunk = Chunk::default();
        chunk.modern = modern;
        let n = chunk.constant(2.0).unwrap();
        chunk.emit_arg(Op::Constant, n, 1);
        chunk.emit_arg(Op::Constant, n, 1);
        chunk.emit(Op::Eq, 1);
        chunk.emit(Op::Halt, 1);

        let mut vm = Vm::new(&chunk);
        for _ in 0..3 {
            assert_eq!(step(&mut vm), VmStatus::Running);
        }
        let expected = if modern {
            Value::Boolean(true)
        } else {
            Value::Number(-1.0)
        };
        assert_eq!(vm.stack, vec![expected]);
    }
}

#[test]
fn terminal_status_dispatch() {
    for (opcode, expected) in [
        (Op::Stop, VmStatus::Stopped),
        (Op::Halt, VmStatus::Halted),
        (Op::System, VmStatus::SystemExit),
    ] {
        let mut chunk = Chunk::default();
        chunk.emit(opcode, 1);
        let mut vm = Vm::new(&chunk);
        assert_eq!(step(&mut vm), expected);
        assert_eq!(vm.ip, 1);
    }
}

#[test]
fn records_and_call_frames() {
    let chunk = crate::compiler::compile(
        r#"
Type Pair
    X As Integer
End Type

Dim p As Pair
p.X = 12
Print Twice(p.X)

Function Twice(n As Integer) As Integer
    Dim x As Integer = n + 1
    Return x + x
End Function
"#,
    )
    .expect("compile sample");
    let mut input = Cursor::new(Vec::<u8>::new());
    let mut output = Vec::new();
    Vm::new(&chunk)
        .run_with_input(&mut input, &mut output)
        .expect("run sample");
    assert_eq!(String::from_utf8(output).unwrap().replace('\r', ""), "26\n");
}

#[test]
fn mixed_extended_opcodes_execute() {
    let mut chunk = Chunk::default();

    chunk.emit(Op::Nop, 1);

    chunk.emit_arg(Op::PushInt, -42i32 as u32, 2);

    chunk.emit_arg(Op::PushInt, 100, 3);

    chunk.emit(Op::Add, 4);

    chunk.emit(Op::Halt, 5);

    let mut vm = Vm::new(&chunk);

    assert_eq!(step(&mut vm), VmStatus::Running);

    assert_eq!((vm.instruction_start, vm.ip), (0, 3));

    assert_eq!(step(&mut vm), VmStatus::Running);

    assert_eq!((vm.instruction_start, vm.ip), (3, 10));

    assert_eq!(step(&mut vm), VmStatus::Running);

    assert_eq!((vm.instruction_start, vm.ip), (10, 17));

    assert_eq!(step(&mut vm), VmStatus::Running);

    assert_eq!(vm.stack, vec![Value::Number(58.0)]);

    assert_eq!(step(&mut vm), VmStatus::Halted);
}

#[test]
fn jump_to_extended_instruction_boundary() {
    let mut chunk = Chunk::default();

    let patch = chunk.emit_arg(Op::Jump, 0, 1);

    chunk.emit_arg(Op::PushInt, 999, 2);

    let target = chunk.code.len();

    chunk.emit_arg(Op::PushInt, 42, 3);

    chunk.emit(Op::Halt, 4);

    chunk.patch(patch, target as u32);

    let mut vm = Vm::new(&chunk);

    // Extended Opcode 중간으로 점프 금지
    assert!(vm.jump(target + 1).is_err());

    // Operand 중간으로 점프 금지
    assert!(vm.jump(target + 3).is_err());

    // 정상 Jump 실행
    assert_eq!(step(&mut vm), VmStatus::Running);

    assert_eq!(vm.ip, target);

    assert_eq!(step(&mut vm), VmStatus::Running);

    assert_eq!(vm.stack, vec![Value::Number(42.0)]);

    assert_eq!(step(&mut vm), VmStatus::Halted);
}

#[test]
fn component_template_apis_execute_without_native_windows() {
    let source = r#"
Dim rows As List = New List()
GuiComponentDefine("Card", 300, 180)
GuiComponentAdd("Card", 0, 1, "Submit", "Button", "OK", 10, 10, 80, 30)
GuiComponentDescribe("Card", rows)
Print GuiComponentId("Card", 100, "Submit")
Print GuiComponentId("Card", 500, "Submit")
Print GuiComponentWidth("Card")
Print rows.Get(0)
GuiComponentDrop("Card")
"#;
    let chunk = crate::compiler::compile(source).unwrap();
    let mut vm = super::Vm::new(&chunk);
    let mut output = Vec::new();
    vm.run_with_input(&mut std::io::Cursor::new(Vec::<u8>::new()), &mut output)
        .unwrap();
    let text = String::from_utf8(output).unwrap();
    assert!(text.contains("101"));
    assert!(text.contains("501"));
    assert!(text.contains("300"));
    assert!(text.contains("SUBMIT"));
}
