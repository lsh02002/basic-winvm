// Array storage and DATA cursor.
use super::{BasicArray, BasicType, Op, Vm, VmStatus};

impl Vm {
    pub(super) fn execute_arrays_data(&mut self, opcode: Op) -> Result<VmStatus, String> {
        use Op::*;
        match opcode {
            ReadData => {
                let value = self
                    .chunk
                    .data
                    .get(self.data_ptr)
                    .ok_or("Out of DATA")?
                    .clone();

                self.data_ptr += 1;

                self.stack.push(value);
            }

            DimArray => {
                let slot = self.arg()?;

                let bounds = self.pop_array_indices()?;

                let base = self.chunk.array_base;

                let mut dimensions = Vec::new();

                for bound in bounds {
                    if bound < base {
                        return Err("subscript out of range".into());
                    }

                    dimensions.push(bound - base + 1);
                }

                let mut total = 1usize;

                for &size in &dimensions {
                    total = total.checked_mul(size).ok_or("array too large")?;

                    if total > 1_000_000 {
                        return Err("array too large".into());
                    }
                }

                let name = self.chunk.arrays.get(slot).ok_or("invalid array slot")?;
                let kind = BasicType::stored(name);
                let default = kind.default_value();
                let array = self.arrays.get_mut(slot).ok_or("invalid array slot")?;

                if array.is_some() {
                    return Err("duplicate DIM".into());
                }

                *array = Some(BasicArray {
                    lower_bound: base,

                    dimensions,
                    values: vec![default; total],
                });
            }

            GetArray => {
                let slot = self.arg()?;
                let indices = self.pop_array_indices()?;

                let array = self
                    .arrays
                    .get(slot)
                    .and_then(Option::as_ref)
                    .ok_or("array not dimensioned")?;

                let offset = array.offset(&indices)?;
                let value = array.values[offset].clone();

                self.stack.push(value);
            }

            SetArray => {
                let slot = self.arg()?;
                let value = self.pop()?;
                let indices = self.pop_array_indices()?;
                let name = self.chunk.arrays.get(slot).ok_or("invalid array slot")?;
                let kind = BasicType::stored(name);
                let value = kind.coerce(value)?;
                let array = self
                    .arrays
                    .get_mut(slot)
                    .and_then(Option::as_mut)
                    .ok_or("array not dimensioned")?;
                let offset = array.offset(&indices)?;

                array.values[offset] = value;
            }

            RestoreData => {
                let index = self.arg()?;

                if index > self.chunk.data.len() {
                    return Err("invalid DATA position".into());
                }

                self.data_ptr = index;
            }
            _ => unreachable!("opcode routed to wrong arrays_data handler"),
        }
        Ok(VmStatus::Running)
    }

    pub(super) fn pop_array_indices(&mut self) -> Result<Vec<usize>, String> {
        let rank = self.pop_number()?;

        if !rank.is_finite() || rank.fract() != 0.0 || !(1.0..=8.0).contains(&rank) {
            return Err("invalid array rank".into());
        }

        let mut indices = Vec::new();

        for _ in 0..rank as usize {
            let n = self.pop_number()?;

            if !n.is_finite() || n.fract() != 0.0 || !(0.0..=1000000.0).contains(&n) {
                return Err("invalid array subscript".into());
            }

            indices.push(n as usize);
        }

        indices.reverse();

        Ok(indices)
    }
}
