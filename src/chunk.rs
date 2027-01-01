use crate::value::{ Value, BasicType };

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Op {
    Constant,
    GetGlobal,
    SetGlobal,
    Add,
    Sub,
    Mul,
    Div,
    Neg,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Print,
    Jump,
    JumpIfFalse,
    Halt,
    ForCheck,
    Input,
    PrintString,
    StringConstant,
    InputString,
    PrintComma,
    PrintSemi,
    PrintTab,
    PrintSpc,
    PrintNewline,
    PrintZone,
    Locate,
    List,
    Stop,
    Cls,
    Color,
    InputRaw,
    InputStringRaw,
    Tron,
    Troff,
    InkeyString,
    InputDollar,
    ReadData,
    DimArray,
    GetArray,
    SetArray,
    OnGoto,
    SetErrorHandler,
    ClearErrorHandler,
    Resume,
    ResumeNext,
    ResumeAt,
    Gosub,
    Return,
    OnGosub,
    OnKeyGosub,
    ClearKeyHandler,
    KeyOn,
    KeyOff,
    KeyStop,
    CallString,
    CallBuiltin,
    Randomize,
    RaiseError,
    And,
    Or,
    Xor,
    Mod,
    Not,
    Eqv,
    Imp,
    Pow,
    IntDiv,
    RestoreData,
    DefineFn,
    CallUser,
    GetLocal,
    ReturnFn,
    Screen,
    Pset,
    Preset,
    Point,
    Line,
    Circle,
    Paint,
    Pcopy,
    GetSprite,
    PutSprite,
    Width,
    Palette,
    KeyDefine,
    KeyDisplay,
    MapCoord,
    SetView,
    SetWindow,
    PointCoord,
    ScreenChar,
    Draw,
    OpenFile,
    CloseFile,
    CloseAll,
    FileWrite,
    FileFinish,
    FileRead,
    KillFile,
    RenameFile,
    FilesList,
    Poke,
    DefSeg,
    Beep,
    System,
    SetTime,
    PrintUsing,
    PlayMusic,
    Sound,
    SetLocal,
    BoolConstant,
    ParseBoolean,
    NewRecord,
    GetField,
    SetFieldPath,
}

impl Op {
    pub fn decode(byte: u8) -> Result<Self, String> {
        use Op::*;

        const OPS: [Op; 119] = [
            Constant,
            GetGlobal,
            SetGlobal,
            Add,
            Sub,
            Mul,
            Div,
            Neg,
            Eq,
            Ne,
            Lt,
            Le,
            Gt,
            Ge,
            Print,
            Jump,
            JumpIfFalse,
            Halt,
            ForCheck,
            Input,
            PrintString,
            StringConstant,
            InputString,
            PrintComma,
            PrintSemi,
            PrintTab,
            PrintSpc,
            PrintNewline,
            PrintZone,
            Locate,
            List,
            Stop,
            Cls,
            Color,
            InputRaw,
            InputStringRaw,
            Tron,
            Troff,
            InkeyString,
            InputDollar,
            ReadData,
            DimArray,
            GetArray,
            SetArray,
            OnGoto,
            SetErrorHandler,
            ClearErrorHandler,
            Resume,
            ResumeNext,
            ResumeAt,
            Gosub,
            Return,
            OnGosub,
            OnKeyGosub,
            ClearKeyHandler,
            KeyOn,
            KeyOff,
            KeyStop,
            CallString,
            CallBuiltin,
            Randomize,
            RaiseError,
            And,
            Or,
            Xor,
            Mod,
            Not,
            Eqv,
            Imp,
            Pow,
            IntDiv,
            RestoreData,
            DefineFn,
            CallUser,
            GetLocal,
            ReturnFn,
            Screen,
            Pset,
            Preset,
            Point,
            Line,
            Circle,
            Paint,
            Pcopy,
            GetSprite,
            PutSprite,
            Width,
            Palette,
            KeyDefine,
            KeyDisplay,
            MapCoord,
            SetView,
            SetWindow,
            PointCoord,
            ScreenChar,
            Draw,
            OpenFile,
            CloseFile,
            CloseAll,
            FileWrite,
            FileFinish,
            FileRead,
            KillFile,
            RenameFile,
            FilesList,
            Poke,
            DefSeg,
            Beep,
            System,
            SetTime,
            PrintUsing,
            PlayMusic,
            Sound,
            SetLocal,
            BoolConstant,
            ParseBoolean,
            NewRecord,
            GetField,
            SetFieldPath,
        ];

        OPS.get(byte as usize)
            .copied()
            .ok_or_else(|| format!("unknown opcode {byte}"))
    }

    pub fn has_operand(self) -> bool {
        matches!(
            self,
            Self::Constant |
                Self::GetGlobal |
                Self::SetGlobal |
                Self::Jump |
                Self::JumpIfFalse |
                Self::PrintString |
                Self::StringConstant |
                Self::Locate |
                Self::Color |
                Self::DimArray |
                Self::GetArray |
                Self::SetArray |
                Self::OnGoto |
                Self::SetErrorHandler |
                Self::ResumeAt |
                Self::Gosub |
                Self::OnGosub |
                Self::OnKeyGosub |
                Self::CallString |
                Self::CallBuiltin |
                Self::Randomize |
                Self::RestoreData |
                Self::DefineFn |
                Self::CallUser |
                Self::GetLocal |
                Self::Screen |
                Self::Pset |
                Self::Preset |
                Self::Line |
                Self::Circle |
                Self::Paint |
                Self::GetSprite |
                Self::PutSprite |
                Self::Palette |
                Self::KeyDisplay |
                Self::MapCoord |
                Self::SetView |
                Self::SetWindow |
                Self::OpenFile |
                Self::FileWrite |
                Self::FileFinish |
                Self::FileRead |
                Self::DefSeg |
                Self::PrintUsing |
                Self::SetLocal |
                Self::BoolConstant |
                Self::NewRecord |
                Self::GetField |
                Self::SetFieldPath
        )
    }
}

#[derive(Debug, Clone)]
pub struct StatementSpan {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone)]
pub struct UserFunction {
    pub slot: usize,
    pub entry: usize,
    pub params: Vec<BasicType>,
    pub result_type: BasicType,
    pub local_types: Vec<BasicType>,
    pub modern: bool,
    pub returns_value: bool,
}

#[derive(Debug, Clone)]
pub struct RecordField {
    pub name: String,
    pub kind: BasicType,
}

#[derive(Debug, Clone)]
pub struct RecordType {
    pub name: String,
    pub fields: Vec<RecordField>,

    pub cells: usize,
    pub depth: usize,
}

#[derive(Debug, Default, Clone)]
pub struct Chunk {
    pub code: Vec<u8>,
    pub constants: Vec<f64>,
    pub globals: Vec<String>,
    pub strings: Vec<String>,
    // One BASIC source line number per byte, for runtime diagnostics.
    pub lines: Vec<u32>,
    pub source_lines: Vec<(u32, String)>,
    pub data: Vec<Value>,
    pub arrays: Vec<String>,
    pub on_tables: Vec<(u32, Vec<u32>)>,
    pub statements: Vec<StatementSpan>,
    pub array_base: usize,
    pub function_names: Vec<String>,
    pub functions: Vec<UserFunction>,
    pub line_addresses: std::collections::HashMap<u32, u32>,
    pub modern: bool,

    pub global_types: Vec<BasicType>,
    pub records: Vec<RecordType>,
    pub field_paths: Vec<Vec<u32>>,
}

impl Chunk {
    pub fn emit(&mut self, op: Op, line: u32) {
        self.code.push(op as u8);
        self.lines.push(line);
    }

    // All operands are u32 little-endian: index or absolute byte offset.
    pub fn emit_arg(&mut self, op: Op, arg: u32, line: u32) -> usize {
        self.emit(op, line);
        let offset = self.code.len();
        self.code.extend_from_slice(&arg.to_le_bytes());
        self.lines.extend([line; 4]);
        offset
    }

    pub fn patch(&mut self, offset: usize, target: u32) {
        self.code[offset..offset + 4].copy_from_slice(&target.to_le_bytes());
    }

    pub fn constant(&mut self, value: f64) -> Result<u32, String> {
        let index = u32::try_from(self.constants.len()).map_err(|_| "too many constants")?;
        self.constants.push(value);
        Ok(index)
    }

    pub fn string_constant(&mut self, value: String) -> Result<u32, String> {
        let index = u32::try_from(self.strings.len()).map_err(|_| "too many strings")?;

        self.strings.push(value);

        Ok(index)
    }

    pub fn read_arg(&self, offset: usize) -> Result<u32, String> {
        let bytes: [u8; 4] = self.code
            .get(offset..offset + 4)
            .ok_or("truncated operand")?
            .try_into()
            .map_err(|_| "truncated operand")?;
        Ok(u32::from_le_bytes(bytes))
    }

    pub fn disassemble(&self) -> Result<String, String> {
        use std::fmt::Write;
        let mut out = String::new();
        let mut ip = 0;
        while ip < self.code.len() {
            let offset = ip;
            let op = Op::decode(self.code[ip])?;
            ip += 1;
            write!(
                out,
                "{offset:04}  {:>5}  {op:?}",
                self.lines.get(offset).copied().unwrap_or(0)
            ).map_err(|e| e.to_string())?;
            if op.has_operand() {
                let arg = self.read_arg(ip)?;
                ip += 4;
                write!(out, " {arg}").map_err(|e| e.to_string())?;
                match op {
                    Op::Constant => {
                        if let Some(value) = self.constants.get(arg as usize) {
                            write!(out, " ({value})").map_err(|e| e.to_string())?;
                        }
                    }
                    Op::GetGlobal | Op::SetGlobal => {
                        if let Some(name) = self.globals.get(arg as usize) {
                            write!(out, " ({name})").map_err(|e| e.to_string())?;
                        }
                    }
                    Op::PrintString | Op::StringConstant => {
                        if let Some(value) = self.strings.get(arg as usize) {
                            write!(out, " ({value:?})").map_err(|e| e.to_string())?;
                        }
                    }
                    _ => {}
                }
            }
            out.push('\n');
        }
        Ok(out)
    }

    pub fn global_type(&self, index: usize) -> Option<BasicType> {
        if self.modern {
            self.global_types.get(index).copied()
        } else {
            self.globals.get(index).map(|name| BasicType::stored(name))
        }
    }

    pub fn default_value(&self, kind: BasicType) -> Result<Value, String> {
        match kind {
            BasicType::Record(type_id) => {
                let record = self.records.get(type_id as usize).ok_or("Invalid record type")?;

                let fields = record.fields
                    .iter()
                    .map(|field| { self.default_value(field.kind) })
                    .collect::<Result<Vec<_>, _>>()?;

                Ok(Value::Record {
                    type_id,
                    fields,
                })
            }

            _ => Ok(kind.default_value()),
        }
    }
}
