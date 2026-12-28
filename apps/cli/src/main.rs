use clap::{Parser, Subcommand, ValueEnum};
use followgrid_cli::doctor::{self, Options};
use followgrid_cli::export;
use followgrid_daemon::McpServer;
use followgrid_os::AppPaths;
use followgrid_store::ReadOnlyStore;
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
    /// Print a meeting as Markdown on stdout, the same text the desktop app copies.
    Export {
        /// The meeting's id.
        meeting_id: String,
        #[arg(long, value_enum, default_value_t = Format::Md)]
        format: Format,
    },
    /// Serve the MCP protocol on stdin/stdout, read-only. Proposing an action needs the
    /// desktop app. No transcript text is served while Local Strict is on, whether set in
    /// the app or with --local-strict.
    Mcp {
        /// Hand out transcript text even with Local Strict on. Only for a client you run
        /// yourself: a client backed by a cloud model would send the transcript out.
        #[arg(long)]
        allow_transcripts: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    /// Markdown with `followgrid://play` links, for Obsidian, Logseq or Notion.
    Md,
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

fn open_read_only(paths: &AppPaths) -> Result<ReadOnlyStore, String> {
    ReadOnlyStore::open_default(paths.db_path()).map_err(|err| {
        format!(
            "cannot read {}: {err} (start the Followgrid desktop app once to create it)",
            paths.db_path().display()
        )
    })
}

/// stdout is the protocol channel here, so every message goes to stderr.
///
/// This process never writes: it opens the database read-only, so it neither takes the
/// instance lock nor competes with the desktop app for the data directory.
fn run_mcp(paths: &AppPaths, local_strict: bool, allow_transcripts: bool) -> Result<(), String> {
    let store = open_read_only(paths)?;
    let server = McpServer::read_only(store, local_strict, allow_transcripts);
    let stdin = io::stdin();
    server
        .serve(stdin.lock(), io::stdout().lock())
        .map_err(|err| format!("stdio failed: {err}"))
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
        Command::Export {
            meeting_id,
            format: Format::Md,
        } => match open_read_only(&paths).and_then(|store| export::markdown(&store, &meeting_id)) {
            Ok(text) => {
                print!("{text}");
                ExitCode::SUCCESS
            }
            Err(message) => {
                eprintln!("followgrid export: {message}");
                ExitCode::FAILURE
            }
        },
        Command::Mcp { allow_transcripts } => {
            match run_mcp(&paths, cli.local_strict, allow_transcripts) {
                Ok(()) => ExitCode::SUCCESS,
                Err(message) => {
                    eprintln!("followgrid mcp: {message}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}
