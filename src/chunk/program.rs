// Full executable program image, independent of the opcode-header version.
// Source text and development-only debug names/paths are not stored for
// Modern BASIC. Legacy LIST retains its line text for compatibility.
use super::{
    BytecodeVersion, Chunk, EventBinding, EventDefinition, Op, RecordField, RecordType,
    StatementSpan, TryRegion, UserFunction,
};
use crate::value::{BasicType, Value};
use std::{collections::HashMap, hash::Hash};

pub(crate) const MAX_PROGRAM: usize = 32 * 1024 * 1024;
const MAX_COUNT: usize = 4_000_000;
const PROGRAM_MAGIC: &[u8; 4] = b"BWBC";
const PROGRAM_VERSION: u16 = 1;

struct Writer {
    bytes: Vec<u8>,
}
impl Writer {
    fn raw(&mut self, bytes: &[u8]) -> Result<(), String> {
        if self.bytes.len().saturating_add(bytes.len()) > MAX_PROGRAM {
            return Err("Program image exceeds 32 MiB".into());
        }
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
    items: usize,
}
impl<'a> Reader<'a> {
    fn raw(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.pos.checked_add(n).ok_or("Image offset overflow")?;
        let bytes = self
            .bytes
            .get(self.pos..end)
            .ok_or("Truncated program image")?;
        self.pos = end;
        Ok(bytes)
    }
    fn count(&mut self) -> Result<usize, String> {
        let n = u32::read(self)? as usize;
        // All encoded items occupy at least one byte. Reject unreasonable
        // allocations before reserving memory, even for corrupted images.
        if n > MAX_COUNT || n > self.bytes.len().saturating_sub(self.pos) {
            return Err("Invalid program item count".into());
        }
        self.items = self.items.checked_add(n).ok_or("Image item limit")?;
        if self.items > MAX_COUNT * 3 {
            return Err("Image item limit".into());
        }
        Ok(n)
    }
}

trait Wire: Sized {
    fn write(&self, w: &mut Writer) -> Result<(), String>;
    fn read(r: &mut Reader<'_>) -> Result<Self, String>;
}

macro_rules! primitive {
    ($ty:ty, $size:expr) => {
        impl Wire for $ty {
            fn write(&self, w: &mut Writer) -> Result<(), String> {
                w.raw(&self.to_le_bytes())
            }
            fn read(r: &mut Reader<'_>) -> Result<Self, String> {
                let bytes: [u8; $size] =
                    r.raw($size)?.try_into().map_err(|_| "Truncated number")?;
                Ok(<$ty>::from_le_bytes(bytes))
            }
        }
    };
}
primitive!(u8, 1);
primitive!(u16, 2);
primitive!(u32, 4);
primitive!(f64, 8);

impl Wire for usize {
    fn write(&self, w: &mut Writer) -> Result<(), String> {
        u32::try_from(*self)
            .map_err(|_| "Program integer too large")?
            .write(w)
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(u32::read(r)? as usize)
    }
}
impl Wire for bool {
    fn write(&self, w: &mut Writer) -> Result<(), String> {
        (*self as u8).write(w)
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        match u8::read(r)? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("Invalid program Boolean".into()),
        }
    }
}
impl Wire for String {
    fn write(&self, w: &mut Writer) -> Result<(), String> {
        if self.len() > MAX_COUNT {
            return Err("Program string too long".into());
        }
        self.len().write(w)?;
        w.raw(self.as_bytes())
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        let n = usize::read(r)?;
        if n > MAX_COUNT {
            return Err("Program string too long".into());
        }
        String::from_utf8(r.raw(n)?.to_vec()).map_err(|_| "Invalid program UTF-8".into())
    }
}
impl<T: Wire> Wire for Vec<T> {
    fn write(&self, w: &mut Writer) -> Result<(), String> {
        if self.len() > MAX_COUNT {
            return Err("Too many program items".into());
        }
        self.len().write(w)?;
        for item in self {
            item.write(w)?;
        }
        Ok(())
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        let n = r.count()?;
        let mut values = Vec::with_capacity(n.min(4096));
        for _ in 0..n {
            values.push(T::read(r)?);
        }
        Ok(values)
    }
}
impl<T: Wire> Wire for Option<T> {
    fn write(&self, w: &mut Writer) -> Result<(), String> {
        self.is_some().write(w)?;
        if let Some(value) = self {
            value.write(w)?;
        }
        Ok(())
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        if bool::read(r)? {
            Ok(Some(T::read(r)?))
        } else {
            Ok(None)
        }
    }
}
impl<A: Wire, B: Wire> Wire for (A, B) {
    fn write(&self, w: &mut Writer) -> Result<(), String> {
        self.0.write(w)?;
        self.1.write(w)
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok((A::read(r)?, B::read(r)?))
    }
}
impl<K: Wire + Eq + Hash + Ord, V: Wire> Wire for HashMap<K, V> {
    fn write(&self, w: &mut Writer) -> Result<(), String> {
        if self.len() > MAX_COUNT {
            return Err("Too many program map items".into());
        }
        self.len().write(w)?;
        let mut keys: Vec<_> = self.keys().collect();
        keys.sort();
        for key in keys {
            key.write(w)?;
            self[key].write(w)?;
        }
        Ok(())
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        let n = r.count()?;
        let mut map = HashMap::with_capacity(n.min(4096));
        for _ in 0..n {
            if map.insert(K::read(r)?, V::read(r)?).is_some() {
                return Err("Duplicate program map key".into());
            }
        }
        Ok(map)
    }
}
impl Wire for BasicType {
    fn write(&self, w: &mut Writer) -> Result<(), String> {
        use BasicType::*;
        let tag: u8 = match self {
            Integer => 0,
            Single => 1,
            Double => 2,
            Text => 3,
            Boolean => 4,
            Record(_) => 5,
            Object(_) => 6,
            List => 7,
            Dictionary => 8,
            Closure => 9,
            Task => 10,
        };
        tag.write(w)?;
        if let Record(id) | Object(id) = self {
            id.write(w)?;
        }
        Ok(())
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        use BasicType::*;
        Ok(match u8::read(r)? {
            0 => Integer,
            1 => Single,
            2 => Double,
            3 => Text,
            4 => Boolean,
            5 => Record(u32::read(r)?),
            6 => Object(u32::read(r)?),
            7 => List,
            8 => Dictionary,
            9 => Closure,
            10 => Task,
            _ => {
                return Err("Unknown program type".into());
            }
        })
    }
}
// The compiler's DATA table only contains literal numbers, strings and
// booleans, never runtime object or task handles.
impl Wire for Value {
    fn write(&self, w: &mut Writer) -> Result<(), String> {
        match self {
            Value::Number(n) => {
                (0u8).write(w)?;
                n.write(w)
            }
            Value::Text(s) => {
                (1u8).write(w)?;
                s.write(w)
            }
            Value::Boolean(b) => {
                (2u8).write(w)?;
                b.write(w)
            }
            _ => Err("Runtime handles cannot be stored in a program image".into()),
        }
    }
    fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(match u8::read(r)? {
            0 => Value::Number(f64::read(r)?),
            1 => Value::Text(String::read(r)?),
            2 => Value::Boolean(bool::read(r)?),
            _ => {
                return Err("Unknown program DATA value".into());
            }
        })
    }
}
macro_rules! fields {
    ($ty:ident { $($field:ident),+ $(,)? }) => {
        impl Wire for $ty {
            fn write(&self, w: &mut Writer) -> Result<(), String> {
                $(self.$field.write(w)?;)+
                Ok(())
            }
            fn read(r: &mut Reader<'_>) -> Result<Self, String> {
                Ok(Self { $($field: Wire::read(r)?),+ })
            }
        }
    };
}
fields!(StatementSpan { start, end });
fields!(UserFunction {
    slot,
    entry,
    params,
    result_type,
    local_types,
    modern,
    returns_value,
});
fields!(RecordField { name, kind });
fields!(RecordType {
    name,
    fields,
    cells,
    depth,
});
fields!(EventDefinition {
    class_id,
    name,
    params,
});
fields!(EventBinding {
    event_id,
    handler_slot,
    line,
});
fields!(TryRegion {
    catch_ip,
    finally_ip,
    end_ip,
});

fn validate(c: &Chunk) -> Result<(), String> {
    if c.code.is_empty() || c.code.len() != c.lines.len() || c.array_base > 1 {
        return Err("Invalid program code or line table".into());
    }
    let starts = c.instruction_starts()?;
    let at = |ip: usize| starts.get(ip).copied().unwrap_or(false);
    let slot_ok = |slot: usize| slot < c.function_names.len();
    let type_ok = |kind: BasicType| match kind {
        BasicType::Record(id) => (id as usize) < c.records.len(),
        BasicType::Object(id) => (id as usize) < c.records.len() && c.class_ids.contains(&id),
        _ => true,
    };
    if c.modern && c.global_types.len() != c.globals.len() {
        return Err("Invalid program global types".into());
    }
    if !c.global_types.iter().copied().all(type_ok)
        || c.class_ids
            .iter()
            .any(|&id| (id as usize) >= c.records.len())
    {
        return Err("Invalid program type ID".into());
    }
    for (i, record) in c.records.iter().enumerate() {
        // Compiler declares referenced value-records first. Recompute their
        // recursive allocation size to prohibit cycles and corrupted sizes.
        let mut cells = 1usize;
        let mut depth = 1usize;
        for field in &record.fields {
            if !type_ok(field.kind) {
                return Err("Invalid record field type".into());
            }
            if let BasicType::Record(id) = field.kind {
                if (id as usize) >= i {
                    return Err("Cyclic or forward value record".into());
                }
                let nested = &c.records[id as usize];
                cells = cells
                    .checked_add(nested.cells)
                    .ok_or("Record size overflow")?;
                depth = depth.max(nested.depth + 1);
            } else {
                cells += 1;
            }
            if cells > 4096 || depth > 32 {
                return Err("Record allocation limit".into());
            }
        }
        if cells != record.cells || depth != record.depth {
            return Err("Invalid record allocation metadata".into());
        }
    }
    for f in &c.functions {
        if !slot_ok(f.slot)
            || !at(f.entry)
            || f.params.len() > 255
            || !f.local_types.starts_with(&f.params)
            || !type_ok(f.result_type)
            || !f.local_types.iter().copied().all(type_ok)
        {
            return Err("Invalid function metadata".into());
        }
    }
    if c.method_slots
        .iter()
        .chain(c.async_slots.iter())
        .any(|&s| !slot_ok(s))
        || c.closure_captures
            .iter()
            .any(|(&s, &n)| (!slot_ok(s) || n > 255))
        || c.events
            .iter()
            .any(|e| (!c.class_ids.contains(&e.class_id) || !e.params.iter().copied().all(type_ok)))
        || c.event_bindings
            .iter()
            .any(|b| ((b.event_id as usize) >= c.events.len() || !slot_ok(b.handler_slot)))
    {
        return Err("Invalid program event or procedure table".into());
    }
    if c.statements
        .iter()
        .any(|s| (!at(s.start) || s.end <= s.start || !(s.end == c.code.len() || at(s.end))))
        || c.statements.windows(2).any(|s| s[0].start > s[1].start)
        || c.line_addresses.values().any(|&ip| !at(ip as usize))
        || c.try_regions.iter().any(|t| {
            !at(t.end_ip as usize)
                || t.catch_ip.is_some_and(|ip| !at(ip as usize))
                || t.finally_ip.is_some_and(|ip| !at(ip as usize))
        })
    {
        return Err("Invalid program control-flow metadata".into());
    }
    let mut ip = 0;
    while ip < c.code.len() {
        let inst = c.decode_at(ip)?;
        ip = inst.next;
        if let Some(arg) = inst.operand {
            let n = arg as usize;
            let valid = match inst.op {
                Op::Jump
                | Op::JumpIfFalse
                | Op::Gosub
                | Op::SetErrorHandler
                | Op::ResumeAt
                | Op::OnKeyGosub => at(n),
                Op::Constant => n < c.constants.len(),
                Op::StringConstant | Op::PrintString => n < c.strings.len(),
                Op::GetGlobal | Op::SetGlobal => n < c.globals.len(),
                Op::DefineFn => n < c.functions.len(),
                Op::CallUser | Op::SpawnTask => slot_ok(n >> 8),
                Op::OnGoto | Op::OnGosub => n < c.on_tables.len(),
                Op::EnterTry => n < c.try_regions.len(),
                Op::RestoreData => n <= c.data.len(),
                _ => true,
            };
            if !valid {
                return Err(format!(
                    "Invalid operand of {:?} at byte {}",
                    inst.op, inst.start
                ));
            }
        }
    }
    Ok(())
}

pub fn encode_program(c: &Chunk) -> Result<Vec<u8>, String> {
    validate(c)?;
    let mut w = Writer { bytes: Vec::new() };
    w.raw(PROGRAM_MAGIC)?;
    PROGRAM_VERSION.write(&mut w)?;
    (c.format_version as u16).write(&mut w)?;
    c.modern.write(&mut w)?;
    c.code.write(&mut w)?;
    c.constants.write(&mut w)?;
    c.globals.write(&mut w)?;
    c.strings.write(&mut w)?;
    c.lines.write(&mut w)?;
    if c.modern {
        Vec::<(u32, String)>::new().write(&mut w)?;
    } else {
        c.source_lines.write(&mut w)?;
    }
    c.data.write(&mut w)?;
    c.arrays.write(&mut w)?;
    c.on_tables.write(&mut w)?;
    c.statements.write(&mut w)?;
    c.array_base.write(&mut w)?;
    c.function_names.write(&mut w)?;
    c.functions.write(&mut w)?;
    c.line_addresses.write(&mut w)?;
    c.global_types.write(&mut w)?;
    c.records.write(&mut w)?;
    c.field_paths.write(&mut w)?;
    c.class_ids.write(&mut w)?;
    c.method_slots.write(&mut w)?;
    c.events.write(&mut w)?;
    c.event_bindings.write(&mut w)?;
    c.try_regions.write(&mut w)?;
    c.closure_captures.write(&mut w)?;
    c.async_slots.write(&mut w)?;
    Ok(w.bytes)
}

pub fn decode_program(bytes: &[u8]) -> Result<Chunk, String> {
    if bytes.len() > MAX_PROGRAM {
        return Err("Program image exceeds 32 MiB".into());
    }
    let mut r = Reader {
        bytes,
        pos: 0,
        items: 0,
    };
    if r.raw(4)? != PROGRAM_MAGIC || u16::read(&mut r)? != PROGRAM_VERSION {
        return Err("Unsupported program image format".into());
    }
    let format_version = BytecodeVersion::from_number(u16::read(&mut r)?)?;
    let c = Chunk {
        format_version,
        modern: Wire::read(&mut r)?,
        code: Wire::read(&mut r)?,
        constants: Wire::read(&mut r)?,
        globals: Wire::read(&mut r)?,
        strings: Wire::read(&mut r)?,
        lines: Wire::read(&mut r)?,
        source_lines: Wire::read(&mut r)?,
        data: Wire::read(&mut r)?,
        arrays: Wire::read(&mut r)?,
        on_tables: Wire::read(&mut r)?,
        statements: Wire::read(&mut r)?,
        array_base: Wire::read(&mut r)?,
        function_names: Wire::read(&mut r)?,
        functions: Wire::read(&mut r)?,
        line_addresses: Wire::read(&mut r)?,
        global_types: Wire::read(&mut r)?,
        records: Wire::read(&mut r)?,
        field_paths: Wire::read(&mut r)?,
        class_ids: Wire::read(&mut r)?,
        method_slots: Wire::read(&mut r)?,
        events: Wire::read(&mut r)?,
        event_bindings: Wire::read(&mut r)?,
        try_regions: Wire::read(&mut r)?,
        closure_captures: Wire::read(&mut r)?,
        async_slots: Wire::read(&mut r)?,
        ..Chunk::default()
    };
    if r.pos != bytes.len() {
        return Err("Trailing program image data".into());
    }
    validate(&c)?;
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn execute(c: &Chunk) -> String {
        let mut out = Vec::new();
        crate::vm::Vm::new(c)
            .run_with_input(&mut std::io::Cursor::new(Vec::<u8>::new()), &mut out)
            .unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn program_roundtrip_runs_modern_and_legacy() {
        let modern = crate::compiler
            ::compile(
                "Function Twice(x As Integer) As Integer\nReturn x * 2\nEnd Function\nDim n As Integer = Twice(21)\nPrint n\n"
            )
            .unwrap();
        let legacy =
            crate::compiler::compile_legacy("10 DATA 42\n20 READ A\n30 PRINT A\n40 END\n").unwrap();
        for original in [modern, legacy] {
            let data = encode_program(&original).unwrap();
            let decoded = decode_program(&data).unwrap();
            assert_eq!(
                original.disassemble().unwrap(),
                decoded.disassemble().unwrap()
            );
            assert_eq!(execute(&original), execute(&decoded));
            assert!(execute(&decoded).contains("42"));
            assert_eq!(encode_program(&decoded).unwrap(), data);
        }
    }

    #[test]
    fn full_ide_program_roundtrip() {
        let compiled =
            crate::compiler::compile(include_str!("../../examples/modern/form_designer_v9.bas"))
                .unwrap();
        let image = encode_program(&compiled).unwrap();
        let decoded = decode_program(&image).unwrap();
        assert_eq!(
            compiled.disassemble().unwrap(),
            decoded.disassemble().unwrap()
        );
        assert!(decoded.source_lines.is_empty());
        assert!(decoded.debug_origins.is_empty());
        assert_eq!(encode_program(&decoded).unwrap(), image);
    }

    #[test]
    fn truncated_and_invalid_images_rejected() {
        let c = crate::compiler::compile("Print 1").unwrap();
        let data = encode_program(&c).unwrap();
        for end in 0..data.len() {
            assert!(decode_program(&data[..end]).is_err());
        }
        let mut extra = data.clone();
        extra.push(0);
        assert!(decode_program(&extra).is_err());
        let mut bad = c.clone();
        bad.lines.clear();
        assert!(encode_program(&bad).is_err());
    }
}

#[cfg(test)]
#[test]
fn imported_gui_package_roundtrip() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/modern/package_demo.bas");
    let c = crate::compiler::compile_file(path).unwrap();
    let data = encode_program(&c).unwrap();
    let decoded = decode_program(&data).unwrap();
    assert_eq!(c.disassemble().unwrap(), decoded.disassemble().unwrap());
}
