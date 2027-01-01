// User-defined record creation and field access.
use super::{ Vm, VmStatus, Chunk, Op, Value, BasicType };

impl Vm {
    pub(super) fn execute_record(&mut self, opcode: Op) -> Result<VmStatus, String> {
        use Op::*;
        match opcode {
            NewRecord => {
                let type_id = u32::try_from(self.arg()?).map_err(|_| "Invalid record type")?;
                let value = self.chunk.default_value(BasicType::Record(type_id))?;

                self.stack.push(value);
            }

            GetField => {
                let index = self.arg()?;
                let value = self.pop()?;

                let Value::Record { fields, .. } = value else {
                    return Err("Field access requires a record".into());
                };

                let field = fields
                    .get(index)
                    .ok_or("Invalid or uninitialized record field")?
                    .clone();

                self.stack.push(field);
            }

            SetFieldPath => {
                let index = self.arg()?;
                let mut record = self.pop()?;
                let value = self.pop()?;
                let path = self.chunk.field_paths.get(index).ok_or("Invalid record field path")?;

                Self::set_record_field(&self.chunk, &mut record, path, value)?;

                self.stack.push(record);
            }
            _ => unreachable!("opcode routed to wrong record handler"),
        }
        Ok(VmStatus::Running)
    }

    pub(super) fn set_record_field(
        chunk: &Chunk,
        target: &mut Value,
        path: &[u32],
        value: Value
    ) -> Result<(), String> {
        let (&index, rest) = path.split_first().ok_or("Empty record field path")?;

        let Value::Record { type_id, fields } = target else {
            return Err("Field assignment requires a record".into());
        };

        let record = chunk.records.get(*type_id as usize).ok_or("Invalid record type")?;
        let kind = record.fields.get(index as usize).ok_or("Invalid record field")?.kind;
        let field = fields.get_mut(index as usize).ok_or("Uninitialized record field")?;

        if rest.is_empty() {
            *field = kind.coerce(value)?;

            Ok(())
        } else {
            Self::set_record_field(chunk, field, rest, value)
        }
    }
}
