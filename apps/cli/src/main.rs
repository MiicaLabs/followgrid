use clap::{Parser, Subcommand};
use followgrid_cli::doctor::{self, Options};
use followgrid_daemon::{Daemon, DaemonConfig};
use followgrid_os::AppPaths;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "followgrid", version, about = "Followgrid command line")]
struct Cli {
    /// Use this directory instead of the per-user data directory.
    #[arg(long, global = true, value_name = "PATH")]
    data_dir: Option<PathBuf>,

    /// Refuse every outbound network request.
    #[arg(long, global = true)]
    local_strict: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check the local installation.
    Doctor {
        /// Machine-readable output.
        #[arg(long)]
        json: bool,
        /// Also write, read and delete a probe secret (the system may ask for permission).
        #[arg(long)]
        check_keychain: bool,
    },
    /// Serve the MCP protocol on stdin/stdout.
    Mcp,
}

fn resolve_paths(data_dir: Option<PathBuf>) -> Result<AppPaths, String> {
    match data_dir {
        Some(root) => Ok(AppPaths::with_root(root)),
        None => AppPaths::from_env().map_err(|err| err.to_string()),
    }
}

fn run_doctor(paths: &AppPaths, json: bool, options: Options) -> ExitCode {
    let report = doctor::run_system(paths, options);
    if json {
        println!("{:#}", report.to_json());
    } else {
        println!("{}", report.render_text());
    }
    ExitCode::from(report.exit_code())
}

/// stdout is the protocol channel here, so every message goes to stderr.
fn run_mcp(paths: AppPaths, local_strict: bool) -> Result<(), String> {
    let mut config = DaemonConfig::new(paths);
    config.local_strict = local_strict;
    let daemon = Daemon::start(config).map_err(|err| format!("cannot start: {err}"))?;
    let server = daemon.handle().mcp_server();
    let stdin = io::stdin();
    let served = server.serve(stdin.lock(), io::stdout().lock());
    let stopped = daemon.shutdown();
    served.map_err(|err| format!("stdio failed: {err}"))?;
    stopped.map_err(|err| format!("shutdown failed: {err}"))
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let paths = match resolve_paths(cli.data_dir) {
        Ok(paths) => paths,
        Err(message) => {
            eprintln!("followgrid: {message}");
            return ExitCode::from(2);
        }
    };
    match cli.command {
        Command::Doctor {
            json,
            check_keychain,
        } => run_doctor(
            &paths,
            json,
            Options {
                check_keychain,
                local_strict: cli.local_strict,
            },
        ),
        Command::Mcp => match run_mcp(paths, cli.local_strict) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("followgrid mcp: {message}");
                ExitCode::FAILURE
            }
        },
    }
}
