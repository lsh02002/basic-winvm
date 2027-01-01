use std::collections::HashMap;

use super::{ BasicType, Op, Value, Vm, VmStatus };

const MAX_COLLECTIONS: usize = 4096;
const MAX_ITEMS: usize = 32767;

// 컬렉션 자료구조
pub(super) enum Collection {
    List(Vec<Value>),
    Dictionary(HashMap<String, Value>),
}

impl Collection {
    fn kind(&self) -> BasicType {
        match self {
            Self::List(_) => BasicType::List,
            Self::Dictionary(_) => BasicType::Dictionary,
        }
    }
}

// List 인덱스 검사
fn index(value: &Value) -> Result<usize, String> {
    match value {
        Value::Number(n) if
            n.is_finite() &&
            n.fract() == 0.0 &&
            *n >= 0.0 &&
            *n <= (MAX_ITEMS as f64)
        => {
            Ok(*n as usize)
        }

        _ => Err("List index must be a non-negative integer".into()),
    }
}

// Dictionary 키 검사
fn key(value: &Value) -> Result<&str, String> {
    match value {
        Value::Text(s) => Ok(s),
        _ => Err("Dictionary key must be String".into()),
    }
}

// 최대 요소 개수 검사
fn check_capacity(len: usize) -> Result<(), String> {
    if len >= MAX_ITEMS { Err("Collection item limit exceeded".into()) } else { Ok(()) }
}

impl Vm {
    pub(super) fn execute_collection(&mut self, opcode: Op) -> Result<VmStatus, String> {
        use Op::*;

        // 컬렉션 생성 및 미초기화 참조
        if matches!(opcode, NewCollection | NullCollection) {
            let kind = match self.arg()? {
                0 => BasicType::List,
                1 => BasicType::Dictionary,

                _ => {
                    return Err("Invalid collection type".into());
                }
            };

            let id = if opcode == NewCollection {
                if self.collections.len() >= MAX_COLLECTIONS {
                    return Err("Collection allocation limit exceeded".into());
                }

                let id = self.collections.len();

                self.collections.push(match kind {
                    BasicType::List => { Collection::List(Vec::new()) }

                    BasicType::Dictionary => { Collection::Dictionary(HashMap::new()) }

                    _ => unreachable!(),
                });

                Some(id)
            } else {
                None
            };

            self.stack.push(Value::Collection {
                kind,
                id,
            });

            return Ok(VmStatus::Running);
        }

        // Opcode별 매개변수 개수
        let argc = match opcode {
            CollectionCount | CollectionClear => 0,

            ListAdd | CollectionGet | CollectionRemove | ListContains | DictionaryContainsKey => 1,

            DictionaryAdd | CollectionSet | ListInsert => 2,

            _ => {
                return Err("Invalid collection instruction".into());
            }
        };

        // 스택에서 매개변수 분리
        let start = self.stack
            .len()
            .checked_sub(argc + 1)
            .ok_or("stack underflow")?;

        let args = self.stack.split_off(start + 1);

        // 컬렉션 참조 가져오기
        let Value::Collection { kind, id } = self.pop()? else {
            return Err("Expected collection".into());
        };

        let id = id.ok_or("Collection variable not set")?;

        let collection = self.collections.get_mut(id).ok_or("Invalid collection reference")?;

        if collection.kind() != kind {
            return Err("Invalid collection type".into());
        }

        // 컬렉션 명령어 실행
        let result = match (collection, opcode) {
            // =========================
            // LIST
            // =========================

            // Add
            (Collection::List(xs), ListAdd) => {
                check_capacity(xs.len())?;

                xs.push(args[0].clone());

                None
            }

            // Insert
            (Collection::List(xs), ListInsert) => {
                let i = index(&args[0])?;

                if i > xs.len() {
                    return Err("List index out of range".into());
                }

                check_capacity(xs.len())?;

                xs.insert(i, args[1].clone());

                None
            }

            // Get
            (Collection::List(xs), CollectionGet) => {
                let i = index(&args[0])?;

                Some(xs.get(i).ok_or("List index out of range")?.clone())
            }

            // Set
            (Collection::List(xs), CollectionSet) => {
                let i = index(&args[0])?;

                *xs.get_mut(i).ok_or("List index out of range")? = args[1].clone();

                None
            }

            // Remove
            (Collection::List(xs), CollectionRemove) => {
                let i = index(&args[0])?;

                if i >= xs.len() {
                    return Err("List index out of range".into());
                }

                xs.remove(i);

                None
            }

            // Contains
            (Collection::List(xs), ListContains) => { Some(Value::Boolean(xs.contains(&args[0]))) }

            // Count
            (Collection::List(xs), CollectionCount) => { Some(Value::Number(xs.len() as f64)) }

            // Clear
            (Collection::List(xs), CollectionClear) => {
                xs.clear();

                None
            }

            // =========================
            // DICTIONARY
            // =========================

            // Add
            (Collection::Dictionary(xs), DictionaryAdd) => {
                let k = key(&args[0])?;

                if xs.contains_key(k) {
                    return Err("Dictionary key already exists".into());
                }

                check_capacity(xs.len())?;

                xs.insert(k.to_owned(), args[1].clone());

                None
            }

            // Get
            (Collection::Dictionary(xs), CollectionGet) => {
                Some(xs.get(key(&args[0])?).ok_or("Dictionary key not found")?.clone())
            }

            // Set
            (Collection::Dictionary(xs), CollectionSet) => {
                let k = key(&args[0])?;

                if !xs.contains_key(k) {
                    check_capacity(xs.len())?;
                }

                xs.insert(k.to_owned(), args[1].clone());

                None
            }

            // Remove
            (Collection::Dictionary(xs), CollectionRemove) => {
                if xs.remove(key(&args[0])?).is_none() {
                    return Err("Dictionary key not found".into());
                }

                None
            }

            // ContainsKey
            (Collection::Dictionary(xs), DictionaryContainsKey) => {
                Some(Value::Boolean(xs.contains_key(key(&args[0])?)))
            }

            // Count
            (Collection::Dictionary(xs), CollectionCount) => {
                Some(Value::Number(xs.len() as f64))
            }

            // Clear
            (Collection::Dictionary(xs), CollectionClear) => {
                xs.clear();

                None
            }

            _ => {
                return Err("Method not supported for collection type".into());
            }
        };

        // 반환값이 있는 경우 스택에 저장
        if let Some(value) = result {
            self.stack.push(value);
        }

        Ok(VmStatus::Running)
    }
}
