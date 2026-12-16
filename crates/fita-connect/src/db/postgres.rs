//! PostgreSQL, read only, through a cursor.
//!
//! Every read is one transaction that cannot write:
//!
//! ```sql
//! BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;
//! SET LOCAL statement_timeout = <ms>;
//! SET LOCAL application_name = 'fita <version>';
//! DECLARE fita_rows NO SCROLL CURSOR FOR <select>;
//! FETCH <fetch_size> FROM fita_rows;   -- until there are no more rows
//! ROLLBACK;
//! ```
//!
//! The `DECLARE` goes through the extended protocol, which refuses more
//! than one statement, so a query cannot carry a second one.

use std::collections::VecDeque;
use std::error::Error as StdError;
use std::sync::Arc;
use std::time::Duration;

use postgres::types::{FromSql, Type};
use postgres::{Client, Config, NoTls, Statement};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::WebPkiServerVerifier;
use rustls::crypto::{verify_tls12_signature, verify_tls13_signature, CryptoProvider};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme,
};
use tokio_postgres_rustls::MakeRustlsConnect;

use super::redacted;
use super::text::{to_text, Kind};
use crate::row::{clean_columns, clean_value, Detected, Row, RowReader};
use crate::ConnectError;

/// Rows fetched at a time when the source does not say.
pub const DEFAULT_FETCH_SIZE: u32 = 5_000;
/// Longest a statement may run when the source does not say.
pub const DEFAULT_STATEMENT_TIMEOUT: Duration = Duration::from_secs(300);
/// Longest to wait for the server to answer a connection.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// The cursor every read declares.
const CURSOR: &str = "fita_rows";

/// What to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Select {
    /// A whole table, as `schema.table` or `table` (schema `public`).
    Table(String),
    /// A query that starts with `select` or `with`.
    Query(String),
}

/// How to read a PostgreSQL source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostgresOptions {
    /// Connection URL, its `${VAR}` already expanded. Never shown.
    pub url: String,
    /// What to read.
    pub select: Select,
    /// Rows fetched at a time.
    pub fetch_size: u32,
    /// Longest a statement may run.
    pub statement_timeout: Duration,
    /// At most this many rows, for a quick test of the source.
    pub limit: Option<u64>,
}

impl PostgresOptions {
    /// Options that read `select` with the defaults.
    pub fn new(url: impl Into<String>, select: Select) -> Self {
        Self {
            url: url.into(),
            select,
            fetch_size: DEFAULT_FETCH_SIZE,
            statement_timeout: DEFAULT_STATEMENT_TIMEOUT,
            limit: None,
        }
    }
}

/// TLS as the `sslmode` of the URL asks for, the way `libpq` reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SslMode {
    /// No TLS.
    Disable,
    /// TLS if the server offers it, otherwise without, with a warning. The
    /// default, as in `libpq`.
    Prefer,
    /// TLS, without checking the certificate.
    Require,
    /// TLS, with a certificate signed by a trusted authority, for any host.
    VerifyCa,
    /// TLS, with a trusted certificate for the host.
    VerifyFull,
}

/// `url` without its `sslmode` parameter, and the mode it asked for.
pub fn split_ssl_mode(url: &str) -> Result<(String, SslMode), String> {
    let Some((base, query)) = url.split_once('?') else {
        return Ok((url.to_string(), SslMode::Prefer));
    };
    let mut mode = SslMode::Prefer;
    let mut kept = Vec::new();
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        match pair.split_once('=') {
            Some(("sslmode", value)) => {
                mode = match value {
                    "disable" => SslMode::Disable,
                    "prefer" | "allow" => SslMode::Prefer,
                    "require" => SslMode::Require,
                    "verify-ca" => SslMode::VerifyCa,
                    "verify-full" => SslMode::VerifyFull,
                    other => {
                        return Err(format!(
                            "sslmode {other:?} is not one of disable, prefer, require, verify-ca, verify-full"
                        ))
                    }
                }
            }
            _ => kept.push(pair),
        }
    }
    let url = if kept.is_empty() {
        base.to_string()
    } else {
        format!("{base}?{}", kept.join("&"))
    };
    Ok((url, mode))
}

/// The `select` a source reads, with the limit of a test.
pub fn select_sql(select: &Select, limit: Option<u64>) -> String {
    let base = match select {
        Select::Table(table) => {
            let (schema, name) = table.split_once('.').unwrap_or(("public", table));
            format!("select * from {}.{}", identifier(schema), identifier(name))
        }
        Select::Query(query) => query.trim().trim_end_matches(';').trim_end().to_string(),
    };
    match limit {
        // Line breaks so a `--` comment at the end of the query ends there.
        Some(limit) => format!("select * from (\n{base}\n) q limit {limit}"),
        None => base,
    }
}

/// An identifier quoted for SQL.
fn identifier(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// A PostgreSQL source read row by row.
pub struct PostgresReader {
    client: Client,
    fetch: Statement,
    fetch_size: usize,
    kinds: Vec<Kind>,
    columns: Vec<String>,
    origin: String,
    buffer: VecDeque<postgres::Row>,
    exhausted: bool,
    finished: bool,
    index: u64,
    detected: Detected,
}

/// Connects, opens the read-only transaction and declares the cursor.
pub fn open_postgres(options: &PostgresOptions) -> Result<PostgresReader, ConnectError> {
    let origin = redacted(&options.url);
    let fail = |message: String| ConnectError::Database {
        origin: origin.clone(),
        message,
    };
    let (url, mode) = split_ssl_mode(&options.url).map_err(fail)?;
    let mut config: Config = url
        .parse()
        .map_err(|_| fail("the connection URL cannot be read; write it like postgres://user:${PASSWORD}@host:5432/db".into()))?;
    config.connect_timeout(CONNECT_TIMEOUT);
    let mut detected = Detected::default();
    let mut client =
        connect(&config, mode, &mut detected).map_err(|error| fail(describe(&error)))?;

    let version = env!("CARGO_PKG_VERSION");
    let timeout_ms = options.statement_timeout.as_millis().max(1);
    client
        .batch_execute(&format!(
            "BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;\n\
             SET LOCAL statement_timeout = {timeout_ms};\n\
             SET LOCAL application_name = 'fita {version}';"
        ))
        .map_err(|error| fail(describe(&error)))?;
    let declare = format!(
        "DECLARE {CURSOR} NO SCROLL CURSOR FOR {}",
        select_sql(&options.select, options.limit)
    );
    client
        .execute(declare.as_str(), &[])
        .map_err(|error| fail(describe(&error)))?;
    let fetch_size = options.fetch_size.max(1);
    let fetch = client
        .prepare(&format!("FETCH {fetch_size} FROM {CURSOR}"))
        .map_err(|error| fail(describe(&error)))?;

    let mut kinds = Vec::new();
    for column in fetch.columns() {
        match Kind::from_name(column.type_().name()) {
            Some(kind) => kinds.push(kind),
            None => {
                return Err(ConnectError::UnsupportedType {
                    origin,
                    column: column.name().to_string(),
                    type_name: column.type_().name().to_string(),
                })
            }
        }
    }
    let (columns, renamed) = clean_columns(fetch.columns().iter().map(|column| column.name()));
    detected.renamed_columns = renamed;
    Ok(PostgresReader {
        client,
        fetch,
        fetch_size: fetch_size as usize,
        kinds,
        columns,
        origin,
        buffer: VecDeque::new(),
        exhausted: false,
        finished: false,
        index: 0,
        detected,
    })
}

/// Connects with the TLS of `mode`. With `prefer`, a server without TLS is
/// read without it and a warning says so.
fn connect(
    config: &Config,
    mode: SslMode,
    detected: &mut Detected,
) -> Result<Client, postgres::Error> {
    let mut config = config.clone();
    match mode {
        SslMode::Disable => {
            config.ssl_mode(postgres::config::SslMode::Disable);
            config.connect(NoTls)
        }
        SslMode::Prefer => {
            config.ssl_mode(postgres::config::SslMode::Require);
            match config.connect(tls(mode)) {
                // The reason is in the cause, under "error performing TLS
                // handshake", so look at the whole chain.
                Err(error) if describe(&error).contains("server does not support TLS") => {
                    detected.warnings.push(
                        "the server does not offer TLS, so the source was read without encryption; set sslmode=require to refuse that".into(),
                    );
                    config.ssl_mode(postgres::config::SslMode::Disable);
                    config.connect(NoTls)
                }
                other => other,
            }
        }
        SslMode::Require | SslMode::VerifyCa | SslMode::VerifyFull => {
            config.ssl_mode(postgres::config::SslMode::Require);
            config.connect(tls(mode))
        }
    }
}

/// What went wrong, without the URL.
fn describe(error: &postgres::Error) -> String {
    if let Some(db) = error.as_db_error() {
        return format!("{} ({})", db.message(), db.code().code());
    }
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        let text = cause.to_string();
        if !message.contains(&text) {
            message.push_str(": ");
            message.push_str(&text);
        }
        source = cause.source();
    }
    message
}

/// The rustls connector for `mode`, with the `ring` provider and the
/// certificates of the system.
fn tls(mode: SslMode) -> MakeRustlsConnect {
    let provider = Arc::new(ring_provider());
    let builder = ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .unwrap_or_else(|_| {
            // The ring provider supports the default protocol versions.
            unreachable!("ring supports TLS 1.2 and 1.3")
        });
    let roots = Arc::new(system_roots());
    let config = match mode {
        SslMode::VerifyFull => builder.with_root_certificates(roots).with_no_client_auth(),
        SslMode::VerifyCa => builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AnyHost::new(roots, provider)))
            .with_no_client_auth(),
        _ => builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AnyCertificate(provider)))
            .with_no_client_auth(),
    };
    MakeRustlsConnect::new(config)
}

/// The `ring` crypto provider. rustls deprecates it for lacking
/// post-quantum key exchange and points to `aws-lc-rs`, whose licenses the
/// project does not accept (`deny.toml`), so fita keeps `ring`.
#[allow(deprecated)]
fn ring_provider() -> CryptoProvider {
    rustls::crypto::ring::default_provider()
}

/// The trusted certificates of the system. One that cannot be read is left
/// out, as `libpq` would.
fn system_roots() -> RootCertStore {
    let mut roots = RootCertStore::empty();
    let found = rustls_native_certs::load_native_certs();
    for certificate in found.certs {
        let _ = roots.add(certificate);
    }
    roots
}

/// `verify-ca`: a certificate a trusted authority signed, for any host.
#[derive(Debug)]
struct AnyHost {
    inner: Arc<WebPkiServerVerifier>,
    provider: Arc<CryptoProvider>,
}

impl AnyHost {
    fn new(roots: Arc<RootCertStore>, provider: Arc<CryptoProvider>) -> Self {
        let inner = WebPkiServerVerifier::builder_with_provider(roots, provider.clone())
            .build()
            .unwrap_or_else(|_| {
                // With no roots every certificate fails, which is what an
                // empty store means.
                WebPkiServerVerifier::builder_with_provider(
                    Arc::new(RootCertStore::empty()),
                    provider.clone(),
                )
                .build()
                .unwrap_or_else(|_| unreachable!("an empty store builds"))
            });
        Self { inner, provider }
    }
}

impl ServerCertVerifier for AnyHost {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        match self.inner.verify_server_cert(
            end_entity,
            intermediates,
            server_name,
            ocsp_response,
            now,
        ) {
            Err(rustls::Error::InvalidCertificate(
                CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. },
            )) => Ok(ServerCertVerified::assertion()),
            other => other,
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// `require` and `prefer`: encryption without checking who signed the
/// certificate, as `libpq` does. The handshake signatures are checked.
#[derive(Debug)]
struct AnyCertificate(Arc<CryptoProvider>);

impl ServerCertVerifier for AnyCertificate {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

/// A value as the server sent it, of any type, or `None` for NULL.
struct Raw<'a>(Option<&'a [u8]>);

impl<'a> FromSql<'a> for Raw<'a> {
    fn from_sql(_: &Type, raw: &'a [u8]) -> Result<Self, Box<dyn StdError + Sync + Send>> {
        Ok(Raw(Some(raw)))
    }

    fn from_sql_null(_: &Type) -> Result<Self, Box<dyn StdError + Sync + Send>> {
        Ok(Raw(None))
    }

    fn accepts(_: &Type) -> bool {
        true
    }
}

impl PostgresReader {
    fn fail(&self, message: String) -> ConnectError {
        ConnectError::Database {
            origin: self.origin.clone(),
            message,
        }
    }

    /// Ends the transaction. Nothing was written, so it is rolled back.
    fn finish(&mut self) -> Result<(), ConnectError> {
        if !self.finished {
            self.finished = true;
            self.client
                .batch_execute(&format!("CLOSE {CURSOR}; ROLLBACK;"))
                .map_err(|error| self.fail(describe(&error)))?;
        }
        Ok(())
    }
}

impl RowReader for PostgresReader {
    fn columns(&self) -> &[String] {
        &self.columns
    }

    fn next_row(&mut self) -> Result<Option<Row>, ConnectError> {
        if self.buffer.is_empty() && !self.exhausted {
            let rows = self
                .client
                .query(&self.fetch, &[])
                .map_err(|error| self.fail(describe(&error)))?;
            self.exhausted = rows.len() < self.fetch_size;
            self.buffer.extend(rows);
        }
        let Some(row) = self.buffer.pop_front() else {
            self.finish()?;
            return Ok(None);
        };
        self.index += 1;
        let mut values = Vec::with_capacity(self.kinds.len());
        for (column, kind) in self.kinds.iter().enumerate() {
            let Raw(bytes) = row
                .try_get::<_, Raw<'_>>(column)
                .map_err(|error| self.fail(describe(&error)))?;
            let value = match bytes {
                None => None,
                Some(bytes) => {
                    let text = to_text(*kind, bytes).map_err(|error| {
                        self.fail(format!(
                            "row {}, column {}: {error}",
                            self.index, self.columns[column]
                        ))
                    })?;
                    match kind {
                        Kind::Text | Kind::Char => clean_value(&text),
                        _ => Some(text),
                    }
                }
            };
            values.push(value);
        }
        Ok(Some(Row {
            line: self.index,
            index: self.index,
            values,
        }))
    }

    fn detected(&self) -> Detected {
        self.detected.clone()
    }

    fn origin(&self) -> String {
        self.origin.clone()
    }
}
