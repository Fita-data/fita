use std::fmt;
use std::path::PathBuf;

/// A problem found in a project file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// File the problem is in, relative to the project folder.
    pub path: PathBuf,
    /// Line of the problem in the file, starting at 1, when it is known.
    pub line: Option<usize>,
    /// Column of the problem in the line, starting at 1 and counted in
    /// characters, when it is known. Only set together with `line`.
    pub column: Option<usize>,
    /// What is wrong.
    pub message: String,
    /// What kind of problem it is, stable in `snake_case`, such as
    /// `unknown_key`: one of [`Issue::CODES`].
    pub code: &'static str,
}

impl Issue {
    /// Every code an issue can have, with what it means.
    pub const CODES: &'static [(&'static str, &'static str)] = &[
        (
            "invalid_config",
            "A value or a combination of values the project cannot have.",
        ),
        (
            "invalid_yaml",
            "The file is not valid YAML, or a value has the wrong type.",
        ),
        (
            "unknown_key",
            "A key the file format does not have, often a typo.",
        ),
        (
            "unsupported_key",
            "A documented key that this version accepts and ignores.",
        ),
        (
            "unsupported_secret",
            "`${secret:name}`, reserved for a later version.",
        ),
        (
            "row_order_ids",
            "`key: _row`: record ids depend on the order of the rows.",
        ),
        (
            "config_warning",
            "Something that works, but is likely not what was meant.",
        ),
        (
            "missing_variable",
            "An environment variable a source names is not set.",
        ),
        (
            "source_unreadable",
            "A source cannot be opened, or lacks a column it maps.",
        ),
    ];

    pub(crate) fn new(path: impl Into<PathBuf>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            line: None,
            column: None,
            message: message.into(),
            code: "invalid_config",
        }
    }

    /// The same issue with `code`.
    pub fn with_code(mut self, code: &'static str) -> Self {
        self.code = code;
        self
    }

    /// An issue at a place in the file. `column` is ignored without `line`.
    pub(crate) fn at(
        path: impl Into<PathBuf>,
        line: Option<usize>,
        column: Option<usize>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            path: path.into(),
            line,
            column: line.and(column),
            message: message.into(),
            code: "invalid_config",
        }
    }
}

impl fmt::Display for Issue {
    /// Writes `path:line:column: message`, leaving out what is not known, so
    /// editors and terminals can jump to the place.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.path.display())?;
        if let Some(line) = self.line {
            write!(f, ":{line}")?;
            if let Some(column) = self.column {
                write!(f, ":{column}")?;
            }
        }
        write!(f, ": {}", self.message)
    }
}

/// Error returned by [`crate::load`].
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// The folder has no `fita.yaml`.
    #[error("{0} is not a Fita project, fita.yaml is missing")]
    NotAProject(PathBuf),
    /// The project has errors. Every error found is listed, with the
    /// warnings found too, as a warning can explain an error.
    #[error("{}", describe(.errors, .warnings))]
    Invalid {
        /// What must be fixed.
        errors: Vec<Issue>,
        /// What the project would warn about if it loaded.
        warnings: Vec<Issue>,
    },
}

fn describe(errors: &[Issue], warnings: &[Issue]) -> String {
    let mut text = format!(
        "the project has {} error(s):\n{}",
        errors.len(),
        list(errors)
    );
    if !warnings.is_empty() {
        text.push_str(&format!(
            "\nand {} warning(s):\n{}",
            warnings.len(),
            list(warnings)
        ));
    }
    text
}

fn list(issues: &[Issue]) -> String {
    let lines: Vec<String> = issues.iter().map(|issue| format!("  {issue}")).collect();
    lines.join("\n")
}
