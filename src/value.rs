#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BasicType {
    Integer,

    #[default]
    Single,

    Double,
    Text,
    Boolean,

    Record(u32),

    Object(u32),

    List,
    Dictionary,

    Closure,

    Task,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Number(f64),
    Text(String),
    Boolean(bool),

    Record {
        type_id: u32,
        fields: Vec<Value>,
    },

    Object {
        type_id: u32,
        object_id: Option<usize>,
    },

    Collection {
        kind: BasicType,
        id: Option<usize>,
    },

    Closure(Option<std::sync::Arc<ClosureValue>>),

    Task(Option<usize>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClosureValue {
    pub slot: usize,
    pub captures: Vec<Value>,
}

impl BasicType {
    pub fn suffix(self) -> char {
        match self {
            Self::Integer => '%',
            Self::Single => '!',
            Self::Double => '#',
            Self::Text => '$',
            Self::Boolean => '?',
            | Self::Record(_)
            | Self::Object(_)
            | Self::List
            | Self::Dictionary
            | Self::Closure
            | Self::Task => '~',
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.chars().last() {
            Some('%') => Some(Self::Integer),
            Some('!') => Some(Self::Single),
            Some('#') => Some(Self::Double),
            Some('$') => Some(Self::Text),
            Some('?') => Some(Self::Boolean),

            _ => None,
        }
    }

    // VM에서 이미 자료형이 결정된 이름 처리
    pub fn stored(name: &str) -> Self {
        Self::from_name(name).unwrap_or(Self::Double)
    }

    pub fn default_value(self) -> Value {
        match self {
            Self::Text => Value::Text(String::new()),
            Self::Boolean => Value::Boolean(false),
            Self::Record(type_id) => {
                Value::Record {
                    type_id,
                    fields: Vec::new(),
                }
            }
            Self::Object(type_id) =>
                Value::Object {
                    type_id,
                    object_id: None,
                },
            Self::List | Self::Dictionary => {
                Value::Collection {
                    kind: self,
                    id: None,
                }
            }
            Self::Closure => Value::Closure(None),
            Self::Task => Value::Task(None),
            _ => Value::Number(0.0),
        }
    }

    pub fn coerce(self, value: Value) -> Result<Value, String> {
        match (self, value) {
            (Self::Task, Value::Task(id)) => { Ok(Value::Task(id)) }
            (Self::Task, _) => { Err("Type mismatch: expected Task".into()) }
            (Self::Closure, Value::Closure(value)) => { Ok(Value::Closure(value)) }
            (Self::Closure, _) => { Err("Type mismatch: expected Closure".into()) }
            (expected @ (Self::List | Self::Dictionary), Value::Collection { kind, id }) if
                expected == kind
            => {
                Ok(Value::Collection { kind, id })
            }
            (Self::List | Self::Dictionary, _) => {
                Err("Type mismatch: expected collection".into())
            }
            (Self::Object(expected), Value::Object { type_id, object_id }) if
                expected == type_id
            => {
                Ok(Value::Object {
                    type_id,
                    object_id,
                })
            }
            (Self::Object(_), _) => {
                Err("Type mismatch: expected object of declared class".into())
            }
            (Self::Record(expected), Value::Record { type_id, fields }) if expected == type_id => {
                Ok(Value::Record {
                    type_id,
                    fields,
                })
            }
            (Self::Record(_), _) => {
                Err("Type mismatch: expected record of the declared type".into())
            }

            (Self::Boolean, Value::Boolean(v)) => { Ok(Value::Boolean(v)) }
            (Self::Boolean, _) => { Err("Type mismatch: expected Boolean".into()) }

            (Self::Text, Value::Text(s)) => { Ok(Value::Text(s)) }
            (Self::Text, _) => { Err("Type mismatch".into()) }

            (kind, Value::Number(n)) => {
                if !n.is_finite() {
                    return Err("Overflow".into());
                }

                let result = match kind {
                    Self::Integer => {
                        let n = n.round();

                        if !(-32768.0..=32767.0).contains(&n) {
                            return Err("Overflow".into());
                        }

                        n
                    }

                    Self::Single => { n as f32 as f64 }
                    Self::Double => n,
                    | Self::Text
                    | Self::Boolean
                    | Self::Record(_)
                    | Self::Object(_)
                    | Self::List
                    | Self::Dictionary
                    | Self::Closure
                    | Self::Task => unreachable!(),
                };

                if !result.is_finite() {
                    return Err("Overflow".into());
                }

                Ok(Value::Number(result))
            }

            _ => Err("Type mismatch".into()),
        }
    }

    pub fn is_collection(self) -> bool {
        matches!(self, Self::List | Self::Dictionary)
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Number(n) => write!(f, "{n}"),
            Self::Text(s) => write!(f, "{s}"),
            Self::Boolean(v) => { f.write_str(if *v { "True" } else { "False" }) }
            Self::Record { type_id, .. } => { write!(f, "<record #{type_id}>") }
            Self::Object { object_id: Some(id), .. } => { write!(f, "<object #{id}>") }
            Self::Object { object_id: None, .. } => { f.write_str("Nothing") }
            Self::Collection { kind, id: Some(id) } => { write!(f, "<{kind:?} #{id}>") }
            Self::Collection { id: None, .. } => { f.write_str("Nothing") }
            Self::Closure(Some(value)) => { write!(f, "<closure #{}>", value.slot) }
            Self::Closure(None) => { f.write_str("Nothing") }
            Self::Task(Some(id)) => { write!(f, "<task #{id}>") }
            Self::Task(None) => { f.write_str("Nothing") }
        }
    }
}
