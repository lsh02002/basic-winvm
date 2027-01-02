use super::{check_name, key, BasicType, Binding, Compiler, LOCAL_SLOT};

impl Compiler {
    pub(in crate::compiler) fn modern_binding(&self, name: &str) -> Option<Binding> {
        let m = self.modern.as_ref()?;
        let name = key(name);

        if let Some((module, member)) = name.split_once('.') {
            if m.current_module.as_deref() == Some(module) {
                return m.scopes.first()?.get(member).copied();
            }

            return m.module_globals.get(module)?.get(member).copied();
        }

        m.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(&name).copied())
    }

    pub(super) fn checked_binding(&self, name: &str) -> Result<Binding, String> {
        let binding = self
            .modern_binding(name)
            .ok_or_else(|| format!("Undefined variable {name}"))?;

        if BasicType::from_name(name).is_some_and(|kind| kind != binding.kind) {
            return Err(format!("Type suffix mismatch: {name}"));
        }

        Ok(binding)
    }

    pub(super) fn allocate_scalar(&mut self, name: &str, kind: BasicType) -> Result<u32, String> {
        if let Some(active) = &self.modern.as_ref().unwrap().active {
            // 함수 또는 서브루틴의 지역 변수
            let locals = &mut self.chunk.functions[active.definition].local_types;

            let slot = u32::try_from(locals.len()).map_err(|_| "Too many locals")?;

            if slot >= LOCAL_SLOT {
                return Err("Too many locals".into());
            }

            locals.push(kind);
            let function_slot = self.chunk.functions[active.definition].slot;
            self.chunk
                .debug_local_names
                .entry(function_slot)
                .or_default()
                .push(name.to_owned());

            Ok(LOCAL_SLOT | slot)
        } else {
            // 모듈 수준 변수
            let slot =
                u32::try_from(self.chunk.globals.len()).map_err(|_| "Too many module slots")?;

            if slot >= LOCAL_SLOT {
                return Err("Too many module slots".into());
            }

            self.chunk
                .globals
                .push(format!("@{slot}:{}{}", key(name), kind.suffix()));

            self.chunk.global_types.push(kind);
            let debug_name = if name.starts_with('@') {
                name.to_owned()
            } else {
                self.modern_symbol(name)
            };
            self.chunk
                .debug_global_names
                .insert(slot as usize, debug_name);

            Ok(slot)
        }
    }

    pub(in crate::compiler) fn modern_scalar_slot(&mut self, name: &str) -> Result<u32, String> {
        // FOR 루프 등에서 생성하는 내부 임시 변수
        if name.starts_with('@') {
            return self.allocate_scalar(name, BasicType::stored(name));
        }

        let binding = self.checked_binding(name)?;

        if binding.array {
            return Err(format!("{name} is an array"));
        }

        Ok(binding.slot)
    }

    pub(in crate::compiler) fn modern_array_slot(&self, name: &str) -> Result<u32, String> {
        let binding = self.checked_binding(name)?;

        if !binding.array {
            return Err(format!("{name} is not an array"));
        }

        Ok(binding.slot)
    }

    pub(super) fn check_declaration(&self, name: &str) -> Result<(), String> {
        check_name(name)?;

        let m = self.modern.as_ref().unwrap();

        if m.class.is_some() && key(name) == "ME" {
            return Err("ME is reserved for the method receiver".into());
        }

        if m.modules.contains(&key(name)) {
            return Err(format!("name {name} is already a module"));
        }

        if m.procedures.contains_key(&self.modern_symbol(&key(name))) {
            return Err(format!("name {name} is already a procedure"));
        }

        if m.scopes.last().unwrap().contains_key(&key(name)) {
            return Err(format!("Duplicate declaration of {name}"));
        }

        Ok(())
    }

    pub(super) fn insert_binding(&mut self, name: &str, binding: Binding) {
        self.modern
            .as_mut()
            .unwrap()
            .scopes
            .last_mut()
            .unwrap()
            .insert(key(name), binding);
    }
}
