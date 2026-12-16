//! Reading PostgreSQL, read only.

use std::time::Duration;

use fita_config::DbSelect;
use fita_connect::db::{expand_vars, redacted};
use fita_connect::{open_postgres, ConnectError, PostgresOptions, RowReader, Select};

/// The options of a PostgreSQL connector, as `Connector::Postgres` holds
/// them.
pub(crate) struct Postgres<'a> {
    pub url: &'a str,
    pub select: &'a DbSelect,
    pub fetch_size: u32,
    pub statement_timeout: Duration,
}

/// Connects with the `${VAR}` of the URL taken from the environment, and
/// opens the read. `limit` reads at most that many rows.
pub(crate) fn open(
    postgres: &Postgres<'_>,
    limit: Option<u64>,
) -> Result<Box<dyn RowReader>, ConnectError> {
    let url = expand_vars(postgres.url, |name| std::env::var(name).ok()).map_err(|error| {
        ConnectError::Database {
            origin: redacted(postgres.url),
            message: format!("{error}; export it before running fita"),
        }
    })?;
    let options = PostgresOptions {
        url,
        select: match postgres.select {
            DbSelect::Table(table) => Select::Table(table.clone()),
            DbSelect::Query(query) => Select::Query(query.clone()),
        },
        fetch_size: postgres.fetch_size,
        statement_timeout: postgres.statement_timeout,
        limit,
    };
    Ok(Box::new(open_postgres(&options)?))
}
