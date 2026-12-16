//! Writing to stdout. A reader that goes away early, such as `fita export …
//! | head`, closes the pipe: that is a normal end, so fita exits with 0 and
//! prints nothing more.

use std::fmt;
use std::io::{self, Write};
use std::process;

/// Prints a line on stdout, like `println!`, ending the program quietly if
/// the reader has gone.
macro_rules! outln {
    () => {
        $crate::out::line(format_args!(""))
    };
    ($($arg:tt)*) => {
        $crate::out::line(format_args!($($arg)*))
    };
}
pub(crate) use outln;

/// Writes `args` and a new line on stdout.
pub fn line(args: fmt::Arguments<'_>) {
    let mut stdout = io::stdout().lock();
    let written = stdout
        .write_fmt(args)
        .and_then(|()| stdout.write_all(b"\n"));
    if let Err(error) = written {
        stdout_failed(&error);
    }
}

/// Stdout as a writer that ends the program quietly if the reader has gone.
pub struct Stdout;

impl Write for Stdout {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        io::stdout().write(buf).inspect_err(stdout_failed)
    }

    fn flush(&mut self) -> io::Result<()> {
        io::stdout().flush().inspect_err(stdout_failed)
    }
}

/// Whether `error` comes from a reader that closed the pipe.
pub fn is_broken_pipe(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause
            .downcast_ref::<io::Error>()
            .is_some_and(|error| error.kind() == io::ErrorKind::BrokenPipe)
    })
}

fn stdout_failed(error: &io::Error) {
    if error.kind() == io::ErrorKind::BrokenPipe {
        process::exit(0);
    }
    // Nowhere else to say it than stderr.
    eprintln!("error: cannot write to stdout: {error}");
    process::exit(1);
}
