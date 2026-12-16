//! The SQL that creates a read-only PostgreSQL role for fita. fita prints
//! it for a person to read and run; it never runs it.

/// What the role may read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantOptions {
    /// Name of the role, such as `fita_reader`.
    pub role: String,
    /// Database to connect to. `None` grants on the database the script
    /// runs in.
    pub database: Option<String>,
    /// Schemas whose tables it reads, `public` if empty. With `tables`,
    /// the schema of the tables written without one.
    pub schemas: Vec<String>,
    /// Tables it reads, as `table` or `schema.table`. Empty reads every
    /// table of `schemas`.
    pub tables: Vec<String>,
}

/// The statements, in the order to run them.
pub fn grant_statements(options: &GrantOptions) -> Vec<String> {
    let role = identifier(&options.role);
    let schemas: Vec<&str> = if options.schemas.is_empty() {
        vec!["public"]
    } else {
        options.schemas.iter().map(String::as_str).collect()
    };
    let mut statements = vec![format!(
        "create role {role} login password '<set-a-password>';"
    )];
    statements.push(match &options.database {
        Some(database) => format!("grant connect on database {} to {role};", identifier(database)),
        None => format!(
            "do $$ begin execute format('grant connect on database %I to %I', current_database(), {}); end $$;",
            literal(&options.role)
        ),
    });
    let tables: Vec<(&str, &str)> = options
        .tables
        .iter()
        .map(|table| table.split_once('.').unwrap_or((schemas[0], table)))
        .collect();
    let mut used: Vec<&str> = if tables.is_empty() {
        schemas.clone()
    } else {
        tables.iter().map(|(schema, _)| *schema).collect()
    };
    let mut seen = std::collections::BTreeSet::new();
    used.retain(|schema| seen.insert(*schema));
    for schema in &used {
        statements.push(format!(
            "grant usage on schema {} to {role};",
            identifier(schema)
        ));
    }
    if tables.is_empty() {
        for schema in &used {
            statements.push(format!(
                "grant select on all tables in schema {} to {role};",
                identifier(schema)
            ));
        }
    } else {
        for (schema, table) in &tables {
            statements.push(format!(
                "grant select on {}.{} to {role};",
                identifier(schema),
                identifier(table)
            ));
        }
    }
    statements.push(format!(
        "alter role {role} set default_transaction_read_only = on;"
    ));
    statements
}

/// The whole script, with a note on how to run it.
pub fn grant_sql(options: &GrantOptions) -> String {
    let mut sql = String::from(
        "-- A read-only role for fita. Change the password, then run this as a\n\
         -- superuser or as the owner of the tables. fita never runs it.\n",
    );
    for statement in grant_statements(options) {
        sql.push_str(&statement);
        sql.push('\n');
    }
    sql
}

/// The reserved key words of PostgreSQL, which a bare name cannot be.
const RESERVED: &[&str] = &[
    "all",
    "analyse",
    "analyze",
    "and",
    "any",
    "array",
    "as",
    "asc",
    "asymmetric",
    "both",
    "case",
    "cast",
    "check",
    "collate",
    "column",
    "constraint",
    "create",
    "current_catalog",
    "current_date",
    "current_role",
    "current_time",
    "current_timestamp",
    "current_user",
    "default",
    "deferrable",
    "desc",
    "distinct",
    "do",
    "else",
    "end",
    "except",
    "false",
    "fetch",
    "for",
    "foreign",
    "from",
    "grant",
    "group",
    "having",
    "in",
    "initially",
    "intersect",
    "into",
    "lateral",
    "leading",
    "limit",
    "localtime",
    "localtimestamp",
    "not",
    "null",
    "offset",
    "on",
    "only",
    "or",
    "order",
    "placing",
    "primary",
    "references",
    "returning",
    "select",
    "session_user",
    "some",
    "symmetric",
    "system_user",
    "table",
    "then",
    "to",
    "trailing",
    "true",
    "union",
    "unique",
    "user",
    "using",
    "variadic",
    "when",
    "where",
    "window",
    "with",
];

/// A name as SQL: bare when PostgreSQL would read it unchanged, quoted
/// otherwise.
fn identifier(name: &str) -> String {
    let bare = name
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_lowercase() || first == '_')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !RESERVED.contains(&name);
    if bare {
        name.to_string()
    } else {
        format!("\"{}\"", name.replace('"', "\"\""))
    }
}

/// A string as an SQL literal.
fn literal(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}
