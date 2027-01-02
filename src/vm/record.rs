// User-defined record creation and field access.
use super::ObjectInstance;
use super::{BasicType, Op, Value, Vm, VmStatus};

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

                let field = self.get_member_field(&value, index)?;

                self.stack.push(field);
            }

            SetFieldPath => {
                let index = self.arg()?;

                let mut target = self.pop()?;
                let value = self.pop()?;

                let path = self
                    .chunk
                    .field_paths
                    .get(index)
                    .ok_or("Invalid record field path")?
                    .clone();

                self.set_member_field(&mut target, &path, value)?;

                self.stack.push(target);
            }
            NewObject | NullObject => {
                let id = u32::try_from(self.arg()?).map_err(|_| "Invalid class")?;

                if !self.chunk.class_ids.contains(&id) {
                    return Err("Invalid class".into());
                }

                let value = if opcode == NewObject {
                    self.new_object(id)?
                } else {
                    BasicType::Object(id).default_value()
                };

                self.stack.push(value);
            }
            _ => unreachable!("opcode routed to wrong record handler"),
        }
        Ok(VmStatus::Running)
    }

    fn new_object(&mut self, type_id: u32) -> Result<Value, String> {
        if self.objects.len() >= 65_536 {
            return Err("Out of memory: object limit".into());
        }

        let record = self
            .chunk
            .records
            .get(type_id as usize)
            .ok_or("Invalid class")?;

        let cells = self
            .object_cells
            .checked_add(record.cells)
            .ok_or("Object cell limit")?;

        if cells > 1_048_576 {
            return Err("Out of memory: object cell limit".into());
        }

        let fields = record
            .fields
            .iter()
            .map(|field| self.chunk.default_value(field.kind))
            .collect::<Result<Vec<_>, _>>()?;
        let id = self.objects.len();

        self.objects.push(ObjectInstance {
            type_id,
            fields,
            event_handlers: Default::default(),
        });

        self.object_cells = cells;

        Ok(Value::Object {
            type_id,
            object_id: Some(id),
        })
    }

    pub(super) fn object_index(&self, value: &Value) -> Result<usize, String> {
        let Value::Object { type_id, object_id } = value else {
            return Err("Expected object".into());
        };

        let id = (*object_id).ok_or("Object variable not set")?;
        let instance = self.objects.get(id).ok_or("Invalid object reference")?;

        if instance.type_id != *type_id {
            return Err("Invalid object class".into());
        }

        Ok(id)
    }

    fn get_member_field(&self, target: &Value, index: usize) -> Result<Value, String> {
        let fields = match target {
            Value::Record { fields, .. } => fields,
            Value::Object { .. } => &self.objects[self.object_index(target)?].fields,

            _ => {
                return Err("Field access requires a record or object".into());
            }
        };

        fields
            .get(index)
            .cloned()
            .ok_or("Invalid or uninitialized field".into())
    }

    fn set_member_field(
        &mut self,
        target: &mut Value,
        path: &[u32],
        value: Value,
    ) -> Result<(), String> {
        let (&index, rest) = path.split_first().ok_or("Empty field path")?;
        let index = index as usize;

        match target {
            // 기존 TYPE / STRUCT 처리
            Value::Record { type_id, fields } => {
                let kind = self.member_kind(*type_id, index)?;

                let field = fields.get_mut(index).ok_or("Uninitialized record field")?;

                if rest.is_empty() {
                    *field = kind.coerce(value)?;
                } else {
                    self.set_member_field(field, rest, value)?;
                }
            }

            // 새로운 CLASS / OBJECT 처리
            Value::Object { .. } => {
                let id = self.object_index(target)?;

                let kind = self.member_kind(self.objects[id].type_id, index)?;

                let mut field = self.objects[id]
                    .fields
                    .get(index)
                    .ok_or("Uninitialized object field")?
                    .clone();

                if rest.is_empty() {
                    field = kind.coerce(value)?;
                } else {
                    self.set_member_field(&mut field, rest, value)?;
                }

                self.objects[id].fields[index] = field;
            }

            _ => {
                return Err("Field assignment requires a record or object".into());
            }
        }

        Ok(())
    }

    fn member_kind(&self, type_id: u32, index: usize) -> Result<BasicType, String> {
        let record = self
            .chunk
            .records
            .get(type_id as usize)
            .ok_or("Invalid record type")?;

        record
            .fields
            .get(index)
            .map(|field| field.kind)
            .ok_or("Invalid record field".into())
    }
}
