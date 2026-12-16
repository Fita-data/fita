//! Tables as Parquet: one column per table column, text as UTF-8 strings,
//! times as UTC timestamps in microseconds, compressed with zstd.

use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use arrow_array::{
    ArrayRef, Float64Array, Int64Array, RecordBatch, StringArray, TimestampMicrosecondArray,
};
use arrow_schema::{DataType, Field, Schema, TimeUnit};
use parquet::arrow::ArrowWriter;
use parquet::basic::{Compression, ZstdLevel};
use parquet::file::properties::WriterProperties;

use crate::{ExportError, Kind, Table, Value};

/// Writes `table` to `path`.
pub fn write(path: &Path, table: &Table) -> Result<(), ExportError> {
    let failed = |message: String| ExportError::Parquet {
        path: path.to_path_buf(),
        message,
    };
    let fields: Vec<Field> = table
        .columns
        .iter()
        .map(|column| Field::new(&column.name, data_type(column.kind), true))
        .collect();
    let schema = Arc::new(Schema::new(fields));
    let arrays: Vec<ArrayRef> = table
        .columns
        .iter()
        .enumerate()
        .map(|(index, column)| array(table, index, column.kind))
        .collect();
    let batch =
        RecordBatch::try_new(schema.clone(), arrays).map_err(|error| failed(error.to_string()))?;
    let file = File::create(path).map_err(|source| ExportError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let properties = WriterProperties::builder()
        .set_compression(Compression::ZSTD(ZstdLevel::default()))
        .build();
    let mut writer = ArrowWriter::try_new(file, schema, Some(properties))
        .map_err(|error| failed(error.to_string()))?;
    writer
        .write(&batch)
        .map_err(|error| failed(error.to_string()))?;
    writer.close().map_err(|error| failed(error.to_string()))?;
    Ok(())
}

fn data_type(kind: Kind) -> DataType {
    match kind {
        Kind::Text => DataType::Utf8,
        Kind::Integer => DataType::Int64,
        Kind::Float => DataType::Float64,
        Kind::Time => DataType::Timestamp(TimeUnit::Microsecond, Some("UTC".into())),
    }
}

/// Column `index` of `table` as an array of `kind`. A value of another
/// kind than its column is written as no value.
fn array(table: &Table, index: usize, kind: Kind) -> ArrayRef {
    let values = table.rows.iter().map(|row| row.get(index));
    match kind {
        Kind::Text => Arc::new(StringArray::from_iter(values.map(|value| match value {
            Some(Value::Text(text)) => Some(text.as_str()),
            _ => None,
        }))),
        Kind::Integer => Arc::new(Int64Array::from_iter(values.map(|value| match value {
            Some(Value::Integer(number)) => Some(*number),
            _ => None,
        }))),
        Kind::Float => Arc::new(Float64Array::from_iter(values.map(|value| match value {
            Some(Value::Float(number)) => Some(*number),
            _ => None,
        }))),
        Kind::Time => Arc::new(
            TimestampMicrosecondArray::from_iter(values.map(|value| match value {
                Some(Value::Time(at)) => Some(at.as_microsecond()),
                _ => None,
            }))
            .with_timezone("UTC"),
        ),
    }
}
