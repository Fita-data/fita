//! `fita review <domain>`: the review screen of `fita-tui` in a terminal,
//! and `fita review list` without one.

use std::io::{self, IsTerminal};
use std::process::ExitCode;

use anyhow::{Context, Result};
use fita_tui::{FileDesk, Order, ReviewSession};

use crate::cli::{Output, ReviewArgs, ReviewListArgs, ReviewOrder, RunArgs};
use crate::out::outln;
use crate::ui::Ui;

pub(super) fn run(args: &ReviewArgs, ui: &Ui) -> Result<ExitCode> {
    // Invariant: clap requires the domain when there is no subcommand.
    let domain = args.domain.clone().unwrap_or_default();
    let interactive =
        io::stdin().is_terminal() && io::stdout().is_terminal() && ui.output == Output::Text;
    if !interactive {
        return super::list::run(&ReviewListArgs { domain }, ui);
    }
    let (dir, project, store) = super::open(ui, &domain)?;
    let pairs = fita_tui::load(&project, &domain, &store)?;
    let order = match args.order {
        ReviewOrder::Confidence => Order::Confidence,
        ReviewOrder::Rule => Order::Rule,
        ReviewOrder::Source => Order::Source,
    };
    let mut session = ReviewSession::new(&domain, pairs, order, !args.mask_personal);
    let mut desk = FileDesk::new(&dir, &project, &store, &domain, crate::author::name(&dir))
        .map_err(anyhow::Error::msg)?;
    let tally = fita_tui::run(&mut session, &mut desk).context("the review screen failed")?;

    outln!(
        "Accepted {}, rejected {}, skipped {}; {} pair(s) still pending.",
        tally.accepted,
        tally.rejected,
        tally.skipped,
        tally.pending
    );
    let decided = tally.accepted + tally.rejected > 0;
    if args.rerun {
        drop(desk);
        return crate::commands::run::run(
            &RunArgs {
                domain,
                reset_ids: false,
                yes: false,
                threads: None,
                fail_on: Vec::new(),
                sources: Vec::new(),
            },
            ui,
        );
    }
    if decided {
        outln!(
            "The decisions are in decisions/{domain}.yaml. Apply them with: fita run {domain}{}",
            ui.project_flag(&dir)
        );
    }
    Ok(ExitCode::SUCCESS)
}
