use jiff::Timestamp;

/// A table to export: named, typed columns and rows of values.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    /// Name, such as `golden` or `customers_master`: the sheet in Excel,
    /// the file name in dbt.
    pub name: String,
    /// The columns, in order.
    pub columns: Vec<Column>,
    /// The rows, each with one value per column.
    pub rows: Vec<Vec<Value>>,
}

/// A column of a [`Table`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    /// Its name.
    pub name: String,
    /// The type of its values.
    pub kind: Kind,
}

/// The type of the values of a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Text.
    Text,
    /// A whole number.
    Integer,
    /// A number with decimals.
    Float,
    /// A moment in time, in UTC.
    Time,
}

/// A value of a [`Table`]. Any column can hold [`Value::Null`].
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// No value.
    Null,
    /// Text, for a [`Kind::Text`] column.
    Text(String),
    /// A whole number, for a [`Kind::Integer`] column.
    Integer(i64),
    /// A number with decimals, for a [`Kind::Float`] column.
    Float(f64),
    /// A moment, for a [`Kind::Time`] column.
    Time(Timestamp),
}

impl Value {
    /// The value as text, as CSV writes it: empty for `Null`, RFC 3339 for
    /// a time.
    pub fn to_text(&self) -> String {
        match self {
            Self::Null => String::new(),
            Self::Text(text) => text.clone(),
            Self::Integer(number) => number.to_string(),
            Self::Float(number) => number.to_string(),
            Self::Time(at) => at.to_string(),
        }
    }
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Text(text.to_string())
    }
}

impl From<Option<String>> for Value {
    fn from(text: Option<String>) -> Self {
        text.map_or(Self::Null, Self::Text)
    }
}

impl From<Option<Timestamp>> for Value {
    fn from(at: Option<Timestamp>) -> Self {
        at.map_or(Self::Null, Self::Time)
    }
}

impl Table {
    /// An empty table named `name` with `columns`.
    pub fn new(name: impl Into<String>, columns: Vec<Column>) -> Self {
        Self {
            name: name.into(),
            columns,
            rows: Vec::new(),
        }
    }

    /// The index of column `name`, if the table has it.
    pub fn column(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|column| column.name == name)
    }
}

impl Column {
    /// A text column.
    pub fn text(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: Kind::Text,
        }
    }

    /// A whole number column.
    pub fn integer(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: Kind::Integer,
        }
    }

    /// A column of numbers with decimals.
    pub fn float(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: Kind::Float,
        }
    }

    /// A column of moments in time.
    pub fn time(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: Kind::Time,
        }
    }
}
