use super::{check_name, BasicType, Compiler, Op, PendingRecord, RecordField, RecordType, Token};

impl Compiler {
    pub(super) fn record_identifier(&mut self) -> Result<String, String> {
        match self.advance() {
            Token::Ident(name) => Ok(name),

            // 기존 BASIC 키워드도 필드 이름으로 허용
            Token::Name => Ok("NAME".into()),
            Token::Width => Ok("WIDTH".into()),
            Token::Color => Ok("COLOR".into()),
            Token::Point => Ok("POINT".into()),
            Token::Key => Ok("KEY".into()),
            Token::Line => Ok("LINE".into()),
            Token::Screen => Ok("SCREEN".into()),
            Token::Window => Ok("WINDOW".into()),
            Token::View => Ok("VIEW".into()),
            Token::List => Ok("LIST".into()),
            Token::Dictionary => Ok("DICTIONARY".into()),

            other => Err(format!("Expected type or field name, got {other:?}")),
        }
    }

    pub(super) fn begin_record(&mut self, is_struct: bool) -> Result<(), String> {
        let m = self.modern.as_ref().unwrap();

        if m.active.is_some() || !m.blocks.is_empty() {
            return Err("TYPE/STRUCT must be declared at module level".into());
        }

        let name = self.record_identifier()?;

        self.expect(Token::Eof)?;

        if BasicType::from_name(&name).is_some()
            || matches!(
                name.as_str(),
                "INTEGER" | "SINGLE" | "DOUBLE" | "STRING" | "BOOLEAN"
            )
        {
            return Err(format!("Invalid record type name {name}"));
        }

        check_name(&name)?;

        if self.modern.as_ref().unwrap().modules.contains(&name) {
            return Err("record name is already a module".into());
        }

        let name = self.modern_symbol(&name);

        if self.chunk.records.iter().any(|record| record.name == name)
            || self.modern.as_ref().unwrap().procedures.contains_key(&name)
        {
            return Err(format!("Duplicate record type {name}"));
        }

        self.modern.as_mut().unwrap().record = Some(PendingRecord {
            name,
            is_struct,
            fields: Vec::new(),
        });

        Ok(())
    }

    pub(super) fn modern_record_line(&mut self) -> Result<(), String> {
        if self.peek() == &Token::Eof {
            return Ok(());
        }

        // END TYPE 또는 END STRUCT 처리
        if self.peek() == &Token::End {
            self.advance();

            let is_struct = match self.advance() {
                Token::Type => false,
                Token::Struct => true,

                _ => {
                    return Err("Expected END TYPE or END STRUCT".into());
                }
            };

            self.expect(Token::Eof)?;

            let record = self.modern.as_mut().unwrap().record.take().unwrap();

            if record.is_struct != is_struct {
                return Err("Record declaration terminator mismatch".into());
            }

            if record.fields.is_empty() {
                return Err("Record type requires at least one field".into());
            }

            let mut cells = 1usize;
            let mut depth = 1usize;

            for field in &record.fields {
                if let BasicType::Record(id) = field.kind {
                    let nested = self
                        .chunk
                        .records
                        .get(id as usize)
                        .ok_or("Invalid nested record")?;

                    cells = cells.checked_add(nested.cells).ok_or("Record too large")?;

                    depth = depth.max(nested.depth + 1);
                } else {
                    cells = cells.checked_add(1).ok_or("Record too large")?;
                }

                if cells > 4096 || depth > 32 {
                    return Err("Record too large or deeply nested".into());
                }
            }

            self.chunk.records.push(RecordType {
                name: record.name,
                fields: record.fields,
                cells,
                depth,
            });

            return Ok(());
        }

        // DIM 필드 선언도 선택적으로 허용
        if self.peek() == &Token::Dim {
            self.advance();
        }

        let name = self.record_identifier()?;

        if BasicType::from_name(&name).is_some() || self.peek() != &Token::As {
            return Err("Record field requires NAME AS TYPE".into());
        }

        let kind = self.parse_type(&name)?;

        self.expect(Token::Eof)?;

        let record = self.modern.as_mut().unwrap().record.as_mut().unwrap();

        if record.fields.iter().any(|field| field.name == name) {
            return Err(format!("Duplicate record field {name}"));
        }

        if record.fields.len() >= 4095 {
            return Err("Too many record fields".into());
        }

        record.fields.push(RecordField { name, kind });

        Ok(())
    }

    fn modern_member_path(&mut self, name: &str) -> Result<Vec<u32>, String> {
        let binding = self.checked_binding(name)?;

        if binding.array {
            return Err("Record arrays are not supported yet".into());
        }

        let mut kind = binding.kind;
        let mut path = Vec::new();

        while self.peek() == &Token::Dot {
            self.advance();

            let field_name = self.record_identifier()?;
            let type_id = match kind {
                BasicType::Record(id) | BasicType::Object(id) => id,

                _ => {
                    return Err(format!("Field {field_name} requires a record or object"));
                }
            };

            let record = self
                .chunk
                .records
                .get(type_id as usize)
                .ok_or("Invalid record type")?;
            let (index, field) = record
                .fields
                .iter()
                .enumerate()
                .find(|(_, field)| field.name == field_name)
                .ok_or_else(|| format!("Unknown field {field_name} in {}", record.name))?;

            path.push(u32::try_from(index).map_err(|_| "Too many record fields")?);

            kind = field.kind;
        }

        if path.is_empty() {
            return Err("Expected field access".into());
        }

        Ok(path)
    }

    pub(in crate::compiler) fn modern_read_member(&mut self, name: &str) -> Result<(), String> {
        if self.checked_binding(name)?.kind.is_collection() {
            return self.modern_method_call(name, false);
        }

        if self.modern_try_property_get(name)? {
            return Ok(());
        }

        if self.tokens.get(self.pos + 2) == Some(&Token::LParen) {
            return self.modern_method_call(name, false);
        }

        let path = self.modern_member_path(name)?;
        let slot = self.modern_scalar_slot(name)?;

        self.emit_arg(Op::GetGlobal, slot);

        for index in path {
            self.emit_arg(Op::GetField, index);
        }

        Ok(())
    }

    pub(in crate::compiler) fn modern_assign_member(&mut self, name: String) -> Result<(), String> {
        if self.modern_try_property_set(&name)? {
            return Ok(());
        }

        let path = self.modern_member_path(&name)?;
        // Const 구조체의 필드 변경 방지
        let slot = if matches!(self.checked_binding(&name)?.kind, BasicType::Object(_)) {
            self.modern_scalar_slot(&name)?
        } else {
            self.writable_global(name)?
        };

        self.expect(Token::Eq)?;
        self.expression(1)?;
        self.emit_arg(Op::GetGlobal, slot);

        let index =
            u32::try_from(self.chunk.field_paths.len()).map_err(|_| "Too many field paths")?;

        self.chunk.field_paths.push(path);
        self.emit_arg(Op::SetFieldPath, index);
        self.emit_arg(Op::SetGlobal, slot);

        Ok(())
    }

    pub(super) fn finish_record(
        &mut self,
        record: PendingRecord,
        is_class: bool,
    ) -> Result<u32, String> {
        if record.fields.is_empty() && !is_class {
            return Err("Record type requires at least one field".into());
        }

        let mut cells = 1usize;
        let mut depth = 1usize;

        for field in &record.fields {
            if let BasicType::Record(id) = field.kind {
                let nested = self
                    .chunk
                    .records
                    .get(id as usize)
                    .ok_or("Invalid nested record")?;

                cells = cells.checked_add(nested.cells).ok_or("Record too large")?;

                depth = depth.max(nested.depth + 1);
            } else {
                cells = cells.checked_add(1).ok_or("Record too large")?;
            }

            if cells > 4096 || depth > 32 {
                return Err("Record too large or deeply nested".into());
            }
        }

        let id = u32::try_from(self.chunk.records.len()).map_err(|_| "Too many types")?;

        self.chunk.records.push(RecordType {
            name: record.name,
            fields: record.fields,
            cells,
            depth,
        });

        Ok(id)
    }
}
