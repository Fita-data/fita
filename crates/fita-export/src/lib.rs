//! Export of the golden records of a domain.
//!
//! [`tables`] turns the result of a run into [`Table`]s: the golden records,
//! their members, links and provenance, the review queue, and the crossref
//! and redirect tables a dbt project reads. [`parquet`], [`xlsx`] and
//! [`csv`] write tables to files, and [`dbt`] writes the three dbt tables
//! to a folder. Nothing here reads the project state: the caller passes it.

pub mod csv;
pub mod dbt;
mod error;
pub mod parquet;
mod table;
pub mod tables;
pub mod xlsx;

pub use error::ExportError;
pub use table::{Column, Kind, Table, Value};
