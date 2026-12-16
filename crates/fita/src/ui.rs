//! What every command shares: where the project is, how to print results,
//! messages and progress, and whether to use color.

use std::env;
use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use anstyle::{AnsiColor, Style};
use anyhow::Result;
use fita_engine::{Phase, Progress};
use indicatif::{ProgressBar, ProgressDrawTarget, ProgressStyle};
use serde::Serialize;

use crate::cli::{Cli, ColorChoice, Output};
use crate::failure;
use crate::out::outln;

/// Version of the JSON documents fita prints with `--output json`.
pub const SCHEMA_VERSION: u32 = 1;

/// The file that makes a folder a project.
const SETTINGS: &str = "fita.yaml";

/// The options every command takes, read once from the arguments.
#[derive(Debug, Clone)]
pub struct Ui {
    /// Text for people or JSON for scripts.
    pub output: Output,
    /// No progress or informative messages on stderr.
    pub quiet: bool,
    /// Whether to color what goes to stderr.
    color_stderr: bool,
    /// Whether to color the text that goes to stdout.
    color_stdout: bool,
    /// `--project` or `FITA_PROJECT`, if given.
    project: Option<PathBuf>,
}

impl Ui {
    /// The options of `cli`.
    pub fn new(cli: &Cli) -> Self {
        Self {
            output: cli.output,
            quiet: cli.quiet,
            color_stderr: use_color(cli.color, io::stderr().is_terminal()),
            color_stdout: use_color(cli.color, io::stdout().is_terminal()),
            project: cli.project.clone(),
        }
    }

    /// Whether the output is JSON.
    pub fn json(&self) -> bool {
        self.output == Output::Json
    }

    /// The project folder: `--project`, or else the current folder if it has
    /// a `fita.yaml`.
    pub fn project(&self) -> Result<PathBuf> {
        if let Some(dir) = &self.project {
            return Ok(dir.clone());
        }
        if Path::new(SETTINGS).is_file() {
            return Ok(PathBuf::from("."));
        }
        Err(failure::usage(
            "project_not_found",
            "no project here: run in a folder with fita.yaml or pass --project",
        ))
    }

    /// `--project <dir>` for the commands fita suggests, or nothing when the
    /// project is the current folder.
    pub fn project_flag(&self, dir: &Path) -> String {
        if dir == Path::new(".") {
            String::new()
        } else {
            format!(" --project {}", dir.display())
        }
    }

    /// Prints `value` on stdout as one JSON document with `schema_version`.
    pub fn print_json<T: Serialize>(&self, value: &T) -> Result<()> {
        outln!("{}", to_json(value)?);
        Ok(())
    }

    /// `warning: message` for stdout, with `warning:` in yellow when stdout
    /// is colored.
    pub fn warning(&self, message: impl AsRef<str>) -> String {
        let label = paint(self.color_stdout, AnsiColor::Yellow, "warning:");
        format!("{label} {}", message.as_ref())
    }

    /// The error line on stderr, and with `--output json` the error document
    /// on stdout.
    pub fn error(&self, code: &str, error: &anyhow::Error) {
        let label = paint(self.color_stderr, AnsiColor::Red, "error:");
        eprintln!("{label} {error:#}");
        if self.json() {
            let document = serde_json::json!({
                "schema_version": SCHEMA_VERSION,
                "error": { "code": code, "message": format!("{error:#}") },
            });
            outln!("{document:#}");
        }
    }

    /// Progress of a run on stderr: a bar when stderr is a terminal, the
    /// output is text and `--quiet` is not given, nothing otherwise.
    pub fn progress(&self) -> RunProgress {
        let show = io::stderr().is_terminal() && !self.quiet && !self.json();
        RunProgress {
            bar: Mutex::new(None),
            show,
        }
    }
}

/// `value` as pretty JSON with `"schema_version": 1` first.
pub fn to_json<T: Serialize>(value: &T) -> Result<String> {
    #[derive(Serialize)]
    struct Document<'a, T> {
        schema_version: u32,
        #[serde(flatten)]
        body: &'a T,
    }
    Ok(serde_json::to_string_pretty(&Document {
        schema_version: SCHEMA_VERSION,
        body: value,
    })?)
}

/// Whether to use color on a stream: `--color`, then `CLICOLOR_FORCE`, then
/// `NO_COLOR`, then whether the stream is a terminal.
pub fn use_color(choice: ColorChoice, terminal: bool) -> bool {
    match choice {
        ColorChoice::Always => true,
        ColorChoice::Never => false,
        ColorChoice::Auto => {
            let set = |name| env::var_os(name).is_some_and(|value| !value.is_empty());
            if env::var_os("CLICOLOR_FORCE").is_some_and(|value| value != "0" && !value.is_empty())
            {
                return true;
            }
            !set("NO_COLOR") && terminal
        }
    }
}

fn paint(color: bool, ansi: AnsiColor, text: &str) -> String {
    if color {
        let style = Style::new().fg_color(Some(ansi.into())).bold();
        format!("{style}{text}{style:#}")
    } else {
        text.to_string()
    }
}

/// The progress bar of `fita run`, one phase after another.
pub struct RunProgress {
    bar: Mutex<Option<ProgressBar>>,
    show: bool,
}

impl Progress for RunProgress {
    fn start(&self, phase: Phase, total: Option<u64>) {
        if !self.show {
            return;
        }
        let bar = match total {
            Some(total) => ProgressBar::new(total).with_style(
                ProgressStyle::with_template("{prefix:>10} [{bar:30}] {pos}/{len} {elapsed}")
                    .unwrap_or_else(|_| ProgressStyle::default_bar())
                    .progress_chars("=> "),
            ),
            None => ProgressBar::new_spinner().with_style(
                ProgressStyle::with_template("{prefix:>10} {spinner} {pos} {elapsed}")
                    .unwrap_or_else(|_| ProgressStyle::default_spinner()),
            ),
        };
        bar.set_draw_target(ProgressDrawTarget::stderr());
        bar.set_prefix(phase.name());
        bar.enable_steady_tick(Duration::from_millis(120));
        if let Ok(mut current) = self.bar.lock() {
            *current = Some(bar);
        }
    }

    fn advance(&self, count: u64) {
        if let Ok(current) = self.bar.lock() {
            if let Some(bar) = current.as_ref() {
                bar.inc(count);
            }
        }
    }

    fn finish(&self, _phase: Phase, count: u64) {
        if let Ok(mut current) = self.bar.lock() {
            if let Some(bar) = current.take() {
                bar.set_position(count);
                bar.finish_and_clear();
            }
        }
    }
}
