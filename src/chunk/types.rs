use crate::value::{BasicType, Value};

use super::Chunk;

impl Chunk {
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
                let record = self
                    .records
                    .get(type_id as usize)
                    .ok_or("Invalid record type")?;

                let fields = record
                    .fields
                    .iter()
                    .map(|field| self.default_value(field.kind))
                    .collect::<Result<Vec<_>, _>>()?;

                Ok(Value::Record { type_id, fields })
            }

            _ => Ok(kind.default_value()),
        }
    }
}
