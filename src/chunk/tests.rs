use super::{Chunk, Op, RecordField, RecordType};
use crate::value::{BasicType, Value};

#[test]
fn existing_opcode_ids_and_operands_are_stable() {
    // Original opcode order and operand flags are intentionally frozen here.
    let expected = [
        (Op::Constant, true),
        (Op::GetGlobal, true),
        (Op::SetGlobal, true),
        (Op::Add, false),
        (Op::Sub, false),
        (Op::Mul, false),
        (Op::Div, false),
        (Op::Neg, false),
        (Op::Eq, false),
        (Op::Ne, false),
        (Op::Lt, false),
        (Op::Le, false),
        (Op::Gt, false),
        (Op::Ge, false),
        (Op::Print, false),
        (Op::Jump, true),
        (Op::JumpIfFalse, true),
        (Op::Halt, false),
        (Op::ForCheck, false),
        (Op::Input, false),
        (Op::PrintString, true),
        (Op::StringConstant, true),
        (Op::InputString, false),
        (Op::PrintComma, false),
        (Op::PrintSemi, false),
        (Op::PrintTab, false),
        (Op::PrintSpc, false),
        (Op::PrintNewline, false),
        (Op::PrintZone, false),
        (Op::Locate, true),
        (Op::List, false),
        (Op::Stop, false),
        (Op::Cls, false),
        (Op::Color, true),
        (Op::InputRaw, false),
        (Op::InputStringRaw, false),
        (Op::Tron, false),
        (Op::Troff, false),
        (Op::InkeyString, false),
        (Op::InputDollar, false),
        (Op::ReadData, false),
        (Op::DimArray, true),
        (Op::GetArray, true),
        (Op::SetArray, true),
        (Op::OnGoto, true),
        (Op::SetErrorHandler, true),
        (Op::ClearErrorHandler, false),
        (Op::Resume, false),
        (Op::ResumeNext, false),
        (Op::ResumeAt, true),
        (Op::Gosub, true),
        (Op::Return, false),
        (Op::OnGosub, true),
        (Op::OnKeyGosub, true),
        (Op::ClearKeyHandler, false),
        (Op::KeyOn, false),
        (Op::KeyOff, false),
        (Op::KeyStop, false),
        (Op::CallString, true),
        (Op::CallBuiltin, true),
        (Op::Randomize, true),
        (Op::RaiseError, false),
        (Op::And, false),
        (Op::Or, false),
        (Op::Xor, false),
        (Op::Mod, false),
        (Op::Not, false),
        (Op::Eqv, false),
        (Op::Imp, false),
        (Op::Pow, false),
        (Op::IntDiv, false),
        (Op::RestoreData, true),
        (Op::DefineFn, true),
        (Op::CallUser, true),
        (Op::GetLocal, true),
        (Op::ReturnFn, false),
        (Op::Screen, true),
        (Op::Pset, true),
        (Op::Preset, true),
        (Op::Point, false),
        (Op::Line, true),
        (Op::Circle, true),
        (Op::Paint, true),
        (Op::Pcopy, false),
        (Op::GetSprite, true),
        (Op::PutSprite, true),
        (Op::Width, false),
        (Op::Palette, true),
        (Op::KeyDefine, false),
        (Op::KeyDisplay, true),
        (Op::MapCoord, true),
        (Op::SetView, true),
        (Op::SetWindow, true),
        (Op::PointCoord, false),
        (Op::ScreenChar, false),
        (Op::Draw, false),
        (Op::OpenFile, true),
        (Op::CloseFile, false),
        (Op::CloseAll, false),
        (Op::FileWrite, true),
        (Op::FileFinish, true),
        (Op::FileRead, true),
        (Op::KillFile, false),
        (Op::RenameFile, false),
        (Op::FilesList, false),
        (Op::Poke, false),
        (Op::DefSeg, true),
        (Op::Beep, false),
        (Op::System, false),
        (Op::SetTime, false),
        (Op::PrintUsing, true),
        (Op::PlayMusic, false),
        (Op::Sound, false),
        (Op::SetLocal, true),
        (Op::BoolConstant, true),
        (Op::ParseBoolean, false),
        (Op::NewRecord, true),
        (Op::GetField, true),
        (Op::SetFieldPath, true),
        (Op::NewObject, true),
        (Op::NullObject, true),
        (Op::AddHandler, true),
        (Op::RemoveHandler, true),
        (Op::RaiseEvent, true),
        (Op::EnterTry, true),
        (Op::LeaveTry, false),
        (Op::EndFinally, false),
        (Op::Throw, false),
        (Op::GetException, false),
        (Op::NewCollection, true),
        (Op::NullCollection, true),
        (Op::ListAdd, false),
        (Op::DictionaryAdd, false),
        (Op::CollectionGet, false),
        (Op::CollectionSet, false),
        (Op::CollectionRemove, false),
        (Op::CollectionCount, false),
        (Op::CollectionClear, false),
        (Op::ListContains, false),
        (Op::DictionaryContainsKey, false),
        (Op::ListInsert, false),
        (Op::MakeClosure, true),          // 141
        (Op::CallClosure, true),          // 142
        (Op::NullClosure, false),         // 143
        (Op::SpawnTask, true),            // 144
        (Op::AwaitTask, false),           // 145
        (Op::DelayTask, false),           // 146
        (Op::NullTask, false),            // 147
        (Op::Discard, false),             // 148
        (Op::GuiOpen, false),             // 149
        (Op::GuiRun, false),              // 150
        (Op::GuiClose, false),            // 151
        (Op::GuiPoll, false),             // 152
        (Op::GuiIsOpen, false),           // 153
        (Op::GuiAddControl, false),       // 154
        (Op::GuiSetText, false),          // 155
        (Op::GuiGetText, false),          // 156
        (Op::GuiSetChecked, false),       // 157
        (Op::GuiIsChecked, false),        // 158
        (Op::GuiAddItem, false),          // 159
        (Op::GuiSelectItem, false),       // 160
        (Op::GuiSelectedIndex, false),    // 161
        (Op::GuiAddHandler, true),        // 162
        (Op::GuiRemoveHandler, true),     // 163
        (Op::GuiSetProgress, false),      // 164
        (Op::GuiGetProgress, false),      // 165
        (Op::GuiAddMenuItem, false),      // 166
        (Op::GuiStartTimer, false),       // 167
        (Op::GuiStopTimer, false),        // 168
        (Op::GuiMessageBox, false),       // 169
        (Op::GuiOpenFileDialog, false),   // 170
        (Op::GuiSaveFileDialog, false),   // 171
        (Op::GuiGridAddColumn, false),    // 172
        (Op::GuiGridAddRow, false),       // 173
        (Op::GuiGridSetCell, false),      // 174
        (Op::GuiGridGetCell, false),      // 175
        (Op::GuiGridSelectedRow, false),  // 176
        (Op::GuiGridRowCount, false),     // 177
        (Op::GuiGridClear, false),        // 178
        (Op::GuiTreeAddNode, false),      // 179
        (Op::GuiTreeSelectedNode, false), // 180
        (Op::GuiTabAdd, false),           // 181
        (Op::GuiTabAttach, false),        // 182
        (Op::GuiTabSelect, false),        // 183
        (Op::GuiTabSelectedIndex, false), // 184
        (Op::DbOpen, false),              // 185
        (Op::DbClose, false),             // 186
        (Op::DbExecute, true),            // 187
        (Op::DbQuery, true),              // 188
        (Op::DbRowCount, false),          // 189
        (Op::DbColumnCount, false),       // 190
        (Op::DbColumnName, false),        // 191
        (Op::DbGet, false),               // 192
        (Op::DbIsNull, false),            // 193
        (Op::DbAffectedRows, false),      // 194
        (Op::DbBegin, false),             // 195
        (Op::DbCommit, false),            // 196
        (Op::DbRollback, false),          // 197
        (Op::DbGridQuery, true),          // 198
        (Op::GuiWindowOpen, false),
        (Op::GuiWindowSelect, false),
        (Op::GuiWindowClose, false),
        (Op::GuiWindowIsOpen, false),
        (Op::GuiCurrentWindow, false),
        (Op::GuiWindowCount, false),
        (Op::GuiWindowCloseAll, false),
        (Op::GuiEventWindow, false),
        (Op::GuiEventControl, false),
        (Op::GuiWindowSetTitle, false),
        (Op::GuiWindowMove, false),
        (Op::GuiWindowVisible, false),
        (Op::GuiWindowFocus, false),
        (Op::GuiControlAnchor, false),
        (Op::GuiControlDock, false),
        (Op::GuiControlMove, false),
        (Op::GuiControlSetEnabled, false),
        (Op::GuiControlIsEnabled, false),
        (Op::GuiControlSetVisible, false),
        (Op::GuiControlIsVisible, false),
        (Op::GuiControlFocus, false),
        (Op::GuiControlX, false),
        (Op::GuiControlY, false),
        (Op::GuiControlWidth, false),
        (Op::GuiControlHeight, false),
        (Op::GuiClientWidth, false),
        (Op::GuiClientHeight, false),
        (Op::GuiLayoutRefresh, false),
        (Op::TaskIsDone, false),
        (Op::TaskHasFailed, false),
        (Op::TaskStatus, false),
    ];

    for (id, &(op, has_operand)) in expected.iter().enumerate() {
        assert_eq!(op as usize, id);
        assert_eq!(Op::decode(id as u16), Ok(op));
        assert_eq!(op.has_operand(), has_operand);
    }
}

#[test]
fn unknown_opcodes_are_rejected() {
    for id in (230u16..=255).chain(343u16..=u16::MAX) {
        assert_eq!(Op::decode(id), Err(format!("unknown opcode {id}")));
    }
}

#[test]
fn emit_patch_and_read_preserve_bytecode_layout() {
    let mut chunk = Chunk::default();

    let offset = chunk.emit_arg(Op::Jump, 0x12345678, 20);
    assert_eq!(offset, 1);
    assert_eq!(chunk.code, vec![Op::Jump as u8, 0x78, 0x56, 0x34, 0x12]);
    assert_eq!(chunk.lines, vec![20; 5]);
    assert_eq!(chunk.read_arg(offset), Ok(0x12345678));

    chunk.patch(offset, 42);
    chunk.emit(Op::Halt, 21);
    assert_eq!(
        chunk.code,
        vec![Op::Jump as u8, 42, 0, 0, 0, Op::Halt as u8]
    );
    assert_eq!(chunk.lines, vec![20, 20, 20, 20, 20, 21]);
    assert_eq!(chunk.read_arg(offset), Ok(42));
    assert_eq!(chunk.read_arg(3), Err("truncated operand".into()));
}

#[test]
fn constant_pools_preserve_insertion_order() {
    let mut chunk = Chunk::default();
    assert_eq!(chunk.constant(12.5), Ok(0));
    assert_eq!(chunk.constant(-2.0), Ok(1));
    assert_eq!(chunk.constant(12.5), Ok(2));
    assert_eq!(chunk.constants, vec![12.5, -2.0, 12.5]);
    assert_eq!(chunk.string_constant("ABC".into()), Ok(0));
    assert_eq!(chunk.string_constant("ABC".into()), Ok(1));
    assert_eq!(chunk.strings, vec!["ABC".to_owned(), "ABC".to_owned()]);
}

#[test]
fn disassembly_preserves_offsets_annotations_and_line_numbers() {
    let mut chunk = Chunk::default();
    let number = chunk.constant(12.5).unwrap();
    let string = chunk.string_constant("ABC".into()).unwrap();
    chunk.globals.push("N%".into());

    chunk.emit_arg(Op::Constant, number, 7);
    chunk.emit_arg(Op::StringConstant, string, 7);
    chunk.emit_arg(Op::GetGlobal, 0, 8);
    chunk.emit(Op::Halt, 9);

    assert_eq!(
        chunk.disassemble(),
        Ok(concat!(
            "0000      7  Constant 0 (12.5)\n",
            "0005      7  StringConstant 0 (\"ABC\")\n",
            "0010      8  GetGlobal 0 (N%)\n",
            "0015      9  Halt\n"
        )
        .into())
    );
}

#[test]
fn disassembly_rejects_truncated_operands_and_unknown_opcodes() {
    let mut chunk = Chunk::default();
    chunk.emit(Op::Constant, 1);
    assert_eq!(chunk.disassemble(), Err("truncated operand".into()));

    chunk.code = vec![255];
    assert_eq!(chunk.disassemble(), Err("truncated extended opcode".into()));
}

#[test]
fn global_types_preserve_legacy_suffixes_and_modern_declarations() {
    let mut chunk = Chunk::default();
    chunk.globals = vec!["N%".into(), "S$".into(), "X".into()];

    assert_eq!(chunk.global_type(0), Some(BasicType::Integer));
    assert_eq!(chunk.global_type(1), Some(BasicType::Text));
    assert_eq!(chunk.global_type(2), Some(BasicType::Double));
    assert_eq!(chunk.global_type(3), None);

    chunk.modern = true;
    chunk.global_types = vec![BasicType::Boolean, BasicType::Double];

    assert_eq!(chunk.global_type(0), Some(BasicType::Boolean));
    assert_eq!(chunk.global_type(1), Some(BasicType::Double));
    assert_eq!(chunk.global_type(2), None);
}

#[test]
fn default_values_include_nested_records() {
    let mut chunk = Chunk::default();
    chunk.records.push(RecordType {
        name: "INNER".into(),
        fields: vec![RecordField {
            name: "TEXT".into(),
            kind: BasicType::Text,
        }],
        cells: 1,
        depth: 1,
    });
    chunk.records.push(RecordType {
        name: "OUTER".into(),
        fields: vec![
            RecordField {
                name: "ITEM".into(),
                kind: BasicType::Record(0),
            },
            RecordField {
                name: "FLAG".into(),
                kind: BasicType::Boolean,
            },
        ],
        cells: 2,
        depth: 2,
    });

    assert_eq!(
        chunk.default_value(BasicType::Integer),
        Ok(Value::Number(0.0))
    );
    assert_eq!(
        chunk.default_value(BasicType::Record(1)),
        Ok(Value::Record {
            type_id: 1,
            fields: vec![
                Value::Record {
                    type_id: 0,
                    fields: vec![Value::Text(String::new())],
                },
                Value::Boolean(false)
            ],
        })
    );
    assert_eq!(
        chunk.default_value(BasicType::Record(2)),
        Err("Invalid record type".into())
    );
}

#[test]
fn mixed_extended_bytecode_encoding() {
    let mut chunk = Chunk::default();

    chunk.emit(Op::Nop, 10);

    let operand = chunk.emit_arg(Op::PushInt, -42i32 as u32, 11);

    chunk.emit(Op::Halt, 12);

    assert_eq!(Op::decode(256), Ok(Op::Nop));

    assert_eq!(Op::decode(257), Ok(Op::PushInt));

    assert_eq!(Op::Nop.encoded_len(), 3);

    assert_eq!(Op::Halt.encoded_len(), 1);

    assert_eq!(operand, 6);

    assert_eq!(
        chunk.code,
        vec![255, 0, 1, 255, 1, 1, 214, 255, 255, 255, 17]
    );

    assert_eq!(
        chunk.lines,
        vec![10, 10, 10, 11, 11, 11, 11, 11, 11, 11, 12]
    );

    let first = chunk.decode_at(0).unwrap();

    assert_eq!(first.op, Op::Nop);
    assert_eq!(first.next, 3);

    let second = chunk.decode_at(3).unwrap();

    assert_eq!(second.op, Op::PushInt);

    assert_eq!(second.operand, Some(-42i32 as u32));

    assert_eq!(second.next, 10);

    let third = chunk.decode_at(10).unwrap();

    assert_eq!(third.op, Op::Halt);

    assert_eq!(
        chunk.instruction_starts().unwrap(),
        vec![true, false, false, true, false, false, false, false, false, false, true]
    );

    assert!(chunk
        .disassemble()
        .unwrap()
        .contains("0003     11  PushInt"));
}

#[test]
fn extended_decoder_rejects_invalid_bytecode() {
    let mut chunk = Chunk::default();

    for (bytes, expected) in [
        (vec![], "instruction pointer out of bounds"),
        (vec![255], "truncated extended opcode"),
        (vec![255, 1], "truncated extended opcode"),
        (vec![255, 17, 0], "Invalid extended opcode ID"),
        (vec![255, 87, 1], "unknown opcode 343"),
        (vec![255, 1, 1], "truncated operand"),
    ] {
        chunk.code = bytes;
        assert_eq!(
            chunk.decode_at(0),
            Err(expected.into()),
            "Failed for bytes: {:?}",
            chunk.code
        );
    }
}

#[test]
fn bytecode_version_header_roundtrip() {
    use crate::chunk::BytecodeVersion;

    for version in [BytecodeVersion::V1, BytecodeVersion::V2] {
        assert_eq!(
            BytecodeVersion::decode_header(&version.encode_header()),
            Ok(version)
        );
    }

    assert!(BytecodeVersion::decode_header(b"BWVM").is_err());

    assert!(BytecodeVersion::decode_header(b"BAD!\x02\x00").is_err());

    assert!(BytecodeVersion::decode_header(b"BWVM\x03\x00").is_err());
}

#[test]
fn v1_compatible_and_upgrade_on_emit() {
    use crate::chunk::BytecodeVersion;

    let mut chunk = Chunk::default();

    chunk.format_version = BytecodeVersion::V1;

    chunk.emit(Op::Halt, 1);

    assert_eq!(chunk.decode_at(0).unwrap().op, Op::Halt);

    chunk.code = vec![255, 0, 1];

    assert_eq!(chunk.decode_at(0), Err("unknown opcode 255".into()));

    chunk.code.clear();
    chunk.lines.clear();

    chunk.emit(Op::Nop, 2);

    assert_eq!(chunk.format_version, BytecodeVersion::V2);

    assert_eq!(chunk.decode_at(0).unwrap().op, Op::Nop);
}

#[test]
fn container_opcode_ids_are_stable() {
    let ops = [
        Op::GuiAddChild,
        Op::GuiRemoveControl,
        Op::GuiControlExists,
        Op::GuiControlParent,
        Op::GuiScrollRange,
        Op::GuiScrollSet,
        Op::GuiScrollGet,
        Op::GuiEditSelect,
        Op::GuiEditAction,
        Op::GuiRichFormat,
        Op::GuiRichBackColor,
    ];

    for (offset, op) in ops.into_iter().enumerate() {
        assert_eq!(Op::decode(274 + (offset as u16)), Ok(op));

        assert!(!op.has_operand());
    }
}

#[test]
fn designer_opcode_ids_are_stable() {
    let ops = [
        Op::GuiEventX,
        Op::GuiEventY,
        Op::GuiEventButton,
        Op::GuiEventButtons,
        Op::GuiEventKey,
        Op::GuiEventScreenX,
        Op::GuiEventScreenY,
        Op::GuiCanvasClear,
        Op::GuiCanvasLine,
        Op::GuiCanvasRect,
        Op::GuiCanvasEllipse,
        Op::GuiCanvasText,
        Op::GuiSplitterBind,
        Op::GuiControlFont,
    ];

    for (offset, op) in ops.into_iter().enumerate() {
        assert_eq!(Op::decode(285 + (offset as u16)), Ok(op));

        assert!(!op.has_operand());
    }
}

#[test]
fn studio_opcode_ids_are_stable() {
    let ops = [
        Op::StudioReadSource,
        Op::StudioWriteSource,
        Op::StudioCheckFile,
        Op::StudioRunFile,
        Op::GuiBasicHighlight,
        Op::GuiEditorPosition,
    ];

    for (offset, op) in ops.into_iter().enumerate() {
        assert_eq!(Op::decode(299 + (offset as u16)), Ok(op));

        assert!(!op.has_operand());

        let mut chunk = Chunk::default();

        chunk.emit(op, 1);

        assert_eq!(chunk.decode_at(0).unwrap().op, op);
    }
}

#[test]
fn studio_project_opcode_ids_are_stable() {
    let ops = [
        Op::StudioPath,
        Op::StudioPathName,
        Op::StudioProjectFiles,
        Op::GuiTabReset,
        Op::GuiListReset,
        Op::GuiEditorFind,
        Op::GuiEditorReplaceAll,
        Op::GuiEditorIndent,
        Op::GuiEditorLockClose,
    ];

    for (i, op) in ops.into_iter().enumerate() {
        assert_eq!(Op::decode(305 + (i as u16)), Ok(op));

        assert!(!op.has_operand());

        let mut chunk = Chunk::default();

        chunk.emit(op, 1);

        assert_eq!(chunk.decode_at(0).unwrap().op, op);
    }
}

#[test]
fn studio_intellisense_opcode_ids_are_stable() {
    let ops = [
        Op::GuiEditorSuggest,
        Op::GuiEditorComplete,
        Op::GuiEditorOutline,
    ];
    for (i, op) in ops.into_iter().enumerate() {
        assert_eq!(Op::decode(318 + (i as u16)), Ok(op));
        assert!(!op.has_operand());
        let mut chunk = Chunk::default();
        chunk.emit(op, 1);
        assert_eq!(chunk.decode_at(0).unwrap().op, op);
    }
}

#[test]
fn studio_debugger_opcode_ids_are_stable() {
    let ops = [
        Op::StudioDebugStart,
        Op::StudioDebugCommand,
        Op::StudioDebugPoll,
        Op::StudioDebugStop,
        Op::GuiEditorCurrentLine,
    ];
    for (i, op) in ops.into_iter().enumerate() {
        assert_eq!(Op::decode(321 + (i as u16)), Ok(op));
        assert!(!op.has_operand());
        let mut chunk = Chunk::default();
        chunk.emit(op, 1);
        assert_eq!(chunk.decode_at(0).unwrap().op, op);
    }
}

#[test]
fn component_opcode_ids_are_stable() {
    let ops = [
        Op::GuiComponentDefine,
        Op::GuiComponentAdd,
        Op::GuiComponentLayout,
        Op::GuiComponentOptions,
        Op::GuiComponentItem,
        Op::GuiComponentColumn,
        Op::GuiComponentValue,
        Op::GuiComponentSave,
        Op::GuiComponentLoad,
        Op::GuiComponentDrop,
        Op::GuiComponentMount,
        Op::GuiComponentId,
        Op::GuiComponentWidth,
        Op::GuiComponentHeight,
        Op::GuiComponentDescribe,
    ];
    for (i, op) in ops.into_iter().enumerate() {
        assert_eq!(Op::decode(326 + (i as u16)), Ok(op));
        assert!(!op.has_operand());
        let mut chunk = Chunk::default();
        chunk.emit(op, 1);
        assert_eq!(chunk.decode_at(0).unwrap().op, op);
    }
}

#[test]
fn build_opcode_ids_are_stable() {
    for (id, op) in [(341, Op::StudioBuildExe), (342, Op::StudioInspectExe)] {
        assert_eq!(Op::decode(id), Ok(op));
        assert!(!op.has_operand());
        let mut chunk = Chunk::default();
        chunk.emit(op, 1);
        assert_eq!(chunk.decode_at(0).unwrap().op, op);
    }
}
