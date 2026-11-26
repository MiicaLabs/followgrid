//! Chrome native messaging host (`sh.followgrid.nmh`). stdout carries framed messages only.

use followgrid_cli::nmh::{Context, serve};
use std::io;
use std::process::ExitCode;

fn main() -> ExitCode {
    let ctx = Context {
        version: env!("CARGO_PKG_VERSION"),
        daemon_reachable: false,
    };
    let stdin = io::stdin();
    let stdout = io::stdout();
    match serve(&mut stdin.lock(), &mut stdout.lock(), &ctx) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("followgrid-nmh: {err}");
            ExitCode::FAILURE
        }
    }
}
