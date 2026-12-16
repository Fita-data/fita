//! `fita docs-cli --out <dir>`: the reference of the command line as
//! Markdown for the documentation site, written from the same definitions
//! as `--help`, so the two never disagree.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::{Arg, ArgAction, Command, CommandFactory};

use crate::cli::{Cli, DocsCliArgs};
use crate::failure::{CODES, EXIT_FAIL_ON, EXIT_RUNTIME, EXIT_USAGE};
use crate::out::outln;
use crate::ui::Ui;

pub fn run(args: &DocsCliArgs, ui: &Ui) -> Result<ExitCode> {
    let mut root = Cli::command();
    root.build();
    let pages = pages(&root);
    fs::create_dir_all(&args.out)
        .with_context(|| format!("cannot create {}", args.out.display()))?;
    for (name, text) in &pages {
        write(&args.out, name, text)?;
    }
    if ui.json() {
        let files: Vec<&String> = pages.iter().map(|(name, _)| name).collect();
        ui.print_json(&serde_json::json!({ "out": args.out, "files": files }))?;
    } else {
        outln!(
            "Wrote {} pages of the CLI reference to {}",
            pages.len(),
            args.out.display()
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn write(dir: &Path, name: &str, text: &str) -> Result<()> {
    let path = dir.join(name);
    fs::write(&path, text).with_context(|| format!("cannot write {}", path.display()))
}

/// Every page, as file name and Markdown: the index, the errors and one
/// per visible command.
pub fn pages(root: &Command) -> Vec<(String, String)> {
    let mut commands = Vec::new();
    collect(root, &mut Vec::new(), &mut commands);
    let mut pages = vec![
        ("index.md".to_string(), index(root, &commands)),
        ("errors.md".to_string(), errors()),
    ];
    for (path, command) in &commands {
        pages.push((file_name(path), page(path, command)));
    }
    pages
}

/// The visible commands under `command`, with their path of names.
fn collect<'a>(
    command: &'a Command,
    path: &mut Vec<&'a str>,
    found: &mut Vec<(Vec<&'a str>, &'a Command)>,
) {
    for sub in command.get_subcommands() {
        if sub.is_hide_set() || sub.get_name() == "help" {
            continue;
        }
        path.push(sub.get_name());
        found.push((path.clone(), sub));
        collect(sub, path, found);
        path.pop();
    }
}

fn file_name(path: &[&str]) -> String {
    format!("{}.md", path.join("-"))
}

/// `text` safe inside a cell of a Markdown table.
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

fn about(command: &Command) -> String {
    command
        .get_long_about()
        .or_else(|| command.get_about())
        .map(ToString::to_string)
        .unwrap_or_default()
}

fn shown(arg: &Arg) -> bool {
    !arg.is_hide_set() && !matches!(arg.get_id().as_str(), "help" | "version")
}

/// How an argument is written, such as `--out <OUT>`, `-q, --quiet` or
/// `<DOMAIN>`.
fn spelling(arg: &Arg) -> String {
    let values = arg
        .get_value_names()
        .map(|names| {
            names
                .iter()
                .map(|name| format!("<{name}>"))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_else(|| format!("<{}>", arg.get_id().as_str().to_uppercase()));
    if arg.is_positional() {
        return values;
    }
    let takes_value = !matches!(
        arg.get_action(),
        ArgAction::SetTrue | ArgAction::SetFalse | ArgAction::Count | ArgAction::Help
    );
    let mut names = Vec::new();
    if let Some(short) = arg.get_short() {
        names.push(format!("-{short}"));
    }
    if let Some(long) = arg.get_long() {
        names.push(format!("--{long}"));
    }
    let names = names.join(", ");
    if takes_value {
        format!("{names} {values}")
    } else {
        names
    }
}

/// What an argument does, with its choices and default.
fn description(arg: &Arg) -> String {
    let mut text = arg
        .get_long_help()
        .or_else(|| arg.get_help())
        .map(|help| {
            let help = help.to_string();
            let help = help.trim_end();
            if help.is_empty() || help.ends_with(['.', ':', ')']) {
                help.to_string()
            } else {
                format!("{help}.")
            }
        })
        .unwrap_or_default();
    let choices: Vec<String> = arg
        .get_possible_values()
        .iter()
        .filter(|value| !value.is_hide_set())
        .map(|value| format!("`{}`", value.get_name()))
        .collect();
    if !choices.is_empty() && arg.get_action().takes_values() {
        let _ = write!(text, " One of {}.", choices.join(", "));
    }
    let defaults: Vec<String> = arg
        .get_default_values()
        .iter()
        .map(|value| value.to_string_lossy().into_owned())
        .collect();
    if !defaults.is_empty() && arg.get_action().takes_values() {
        let _ = write!(text, " Default: `{}`.", defaults.join(", "));
    }
    if let Some(variable) = arg.get_env() {
        let _ = write!(text, " Also read from `{}`.", variable.to_string_lossy());
    }
    cell(text.trim())
}

/// The table of `args`, or nothing.
fn table(out: &mut String, title: &str, args: &[&Arg]) {
    if args.is_empty() {
        return;
    }
    let _ = writeln!(out, "## {title}\n");
    let _ = writeln!(out, "| | |\n|---|---|");
    for arg in args {
        let _ = writeln!(out, "| `{}` | {} |", cell(&spelling(arg)), description(arg));
    }
    out.push('\n');
}

/// The text after the options: examples as a shell block, the rest as
/// paragraphs.
fn after_help(out: &mut String, command: &Command) {
    let Some(text) = command.get_after_help().map(ToString::to_string) else {
        return;
    };
    let mut lines = text.lines().peekable();
    if lines.peek().map(|line| line.trim()) == Some("Examples:") {
        lines.next();
        let _ = writeln!(out, "## Examples\n\n```sh");
        while let Some(line) = lines.next_if(|line| line.starts_with("  ")) {
            let _ = writeln!(out, "{}", line.trim_start());
        }
        let _ = writeln!(out, "```\n");
    }
    let rest: Vec<&str> = lines.collect();
    let rest = rest.join("\n");
    for paragraph in rest.split("\n\n") {
        let paragraph = paragraph.split_whitespace().collect::<Vec<_>>().join(" ");
        if !paragraph.is_empty() {
            let _ = writeln!(out, "{paragraph}\n");
        }
    }
}

fn page(path: &[&str], command: &Command) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# fita {}\n", path.join(" "));
    let _ = writeln!(out, "{}\n", about(command));
    let usage = command.clone().render_usage().to_string();
    let usage = usage.trim_start_matches("Usage:").trim();
    let _ = writeln!(out, "```text\n{usage}\n```\n");

    let subcommands: Vec<&Command> = command
        .get_subcommands()
        .filter(|sub| !sub.is_hide_set() && sub.get_name() != "help")
        .collect();
    if !subcommands.is_empty() {
        let _ = writeln!(out, "## Commands\n\n| | |\n|---|---|");
        for sub in subcommands {
            let mut sub_path = path.to_vec();
            sub_path.push(sub.get_name());
            let _ = writeln!(
                out,
                "| [`{}`]({}) | {} |",
                sub.get_name(),
                file_name(&sub_path),
                cell(&sub.get_about().map(ToString::to_string).unwrap_or_default())
            );
        }
        out.push('\n');
    }
    let own: Vec<&Arg> = command
        .get_arguments()
        .filter(|arg| shown(arg) && !arg.is_global_set())
        .collect();
    let positional: Vec<&Arg> = own
        .iter()
        .copied()
        .filter(|arg| arg.is_positional())
        .collect();
    let options: Vec<&Arg> = own
        .iter()
        .copied()
        .filter(|arg| !arg.is_positional())
        .collect();
    table(&mut out, "Arguments", &positional);
    table(&mut out, "Options", &options);
    let _ = writeln!(
        out,
        "The [global options](index.md#global-options) work with every command.\n"
    );
    after_help(&mut out, command);
    out
}

fn index(root: &Command, commands: &[(Vec<&str>, &Command)]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# fita\n\n{}\n", about(root));
    let _ = writeln!(out, "## Commands\n\n| | |\n|---|---|");
    for (path, command) in commands {
        let _ = writeln!(
            out,
            "| [`fita {}`]({}) | {} |",
            path.join(" "),
            file_name(path),
            cell(
                &command
                    .get_about()
                    .map(ToString::to_string)
                    .unwrap_or_default()
            )
        );
    }
    out.push('\n');
    let global: Vec<&Arg> = root
        .get_arguments()
        .filter(|arg| shown(arg) && arg.is_global_set())
        .collect();
    table(&mut out, "Global options", &global);
    let _ = writeln!(
        out,
        "## Exit status\n\n| | |\n|---|---|\n| `0` | Success. |\n| `{EXIT_RUNTIME}` | An error while running: an unreadable file, a database that does not answer. |\n| `{EXIT_USAGE}` | Invalid use: wrong arguments or an invalid project. |\n| `{EXIT_FAIL_ON}` | The command finished, but found what `--fail-on` asked to fail on. |\n\nEvery error has a stable code: see [errors](errors.md).\n"
    );
    out
}

fn errors() -> String {
    let mut out = String::from(
        "# Error codes\n\nEvery error prints one line `error: …` on stderr. With `--output json` it also prints `{\"schema_version\": 1, \"error\": {\"code\": \"…\", \"message\": \"…\"}}` on stdout. The codes do not change between versions.\n\n| Code | Exit status | When |\n|---|---|---|\n",
    );
    for (code, exit, when) in CODES {
        let _ = writeln!(out, "| `{code}` | {exit} | {} |", cell(when));
    }
    out.push_str(
        "\n## Problems found by fita validate\n\n`fita validate --output json` lists each error and warning as `{\"file\", \"line\", \"column\", \"code\", \"message\"}`, with one of these codes.\n\n| Code | What |\n|---|---|\n",
    );
    for (code, what) in fita_config::Issue::CODES {
        let _ = writeln!(out, "| `{code}` | {} |", cell(what));
    }
    out
}
