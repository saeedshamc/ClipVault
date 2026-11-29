//! ClipVault daemon entry point and CLI client.

mod app;
mod instance;
mod ipc;
mod logging;
mod service;
mod shutdown;
mod supervisor;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use clipvault_core::ipc::{Command, Request, Response, ResponseBody, ResponseResult};
use clipvault_platform::Autostart;

#[derive(Debug, Parser)]
#[command(
    name = "clipvault-daemon",
    version,
    about = "ClipVault background daemon and CLI"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Run the always-on daemon (default when no subcommand is given).
    Run,
    /// List recent clipboard items.
    List {
        #[arg(long, default_value_t = 50)]
        limit: u32,
        #[arg(long, default_value_t = 0)]
        offset: u32,
    },
    /// Full-text search.
    Search {
        query: String,
        #[arg(long, default_value_t = 50)]
        limit: u32,
    },
    /// Delete one item by id.
    Delete { id: i64 },
    /// Clear the entire history.
    Clear,
    /// Pause clipboard capture.
    Pause,
    /// Resume clipboard capture.
    Resume,
    /// Show daemon status.
    Status,
    /// Ping the daemon.
    Ping,
    /// Paste a history item back onto the system clipboard.
    Paste { id: i64 },
    /// Pin or unpin a history item.
    Pin {
        id: i64,
        #[arg(long)]
        pinned: bool,
    },
    /// Install login autostart for the daemon.
    #[command(name = "install-autostart")]
    InstallAutostart,
    /// Remove login autostart for the daemon.
    #[command(name = "uninstall-autostart")]
    UninstallAutostart,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command.unwrap_or(Commands::Run) {
        Commands::Run => service::run_daemon(),
        Commands::List { limit, offset } => {
            init_client_tracing();
            print_response(client_cmd(Command::List { limit, offset })?)
        }
        Commands::Search { query, limit } => {
            init_client_tracing();
            print_response(client_cmd(Command::Search { query, limit })?)
        }
        Commands::Delete { id } => {
            init_client_tracing();
            print_response(client_cmd(Command::Delete { id })?)
        }
        Commands::Clear => {
            init_client_tracing();
            print_response(client_cmd(Command::Clear)?)
        }
        Commands::Pause => {
            init_client_tracing();
            print_response(client_cmd(Command::Pause)?)
        }
        Commands::Resume => {
            init_client_tracing();
            print_response(client_cmd(Command::Resume)?)
        }
        Commands::Status => {
            init_client_tracing();
            print_response(client_cmd(Command::Status)?)
        }
        Commands::Ping => {
            init_client_tracing();
            print_response(client_cmd(Command::Ping)?)
        }
        Commands::Paste { id } => {
            init_client_tracing();
            print_response(client_cmd(Command::Paste { id })?)
        }
        Commands::Pin { id, pinned } => {
            init_client_tracing();
            print_response(client_cmd(Command::Pin { id, pinned })?)
        }
        Commands::InstallAutostart => {
            init_client_tracing();
            install_autostart()
        }
        Commands::UninstallAutostart => {
            init_client_tracing();
            uninstall_autostart()
        }
    }
}

fn init_client_tracing() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .with_target(false)
        .try_init();
}

fn client_cmd(cmd: Command) -> Result<Response> {
    let req = Request::new(1, cmd);
    ipc::call(&req).context("IPC request failed — is clipvault-daemon running?")
}

fn print_response(resp: Response) -> Result<()> {
    match resp.body {
        ResponseBody::Err { error } => bail!("{error}"),
        ResponseBody::Ok { result } => {
            match result {
                ResponseResult::Pong { version } => {
                    println!("pong clipvault-daemon {version}");
                }
                ResponseResult::Items { items } => {
                    for item in items {
                        println!(
                            "{}\t{}\t{}\t{}",
                            item.id,
                            item.kind.as_str(),
                            item.total_size,
                            item.searchable_text.replace('\n', " ")
                        );
                    }
                }
                ResponseResult::Cleared { deleted } => println!("cleared {deleted} items"),
                ResponseResult::Deleted { id } => println!("deleted {id}"),
                ResponseResult::Status {
                    paused,
                    item_count,
                    total_bytes,
                } => {
                    println!("paused={paused} items={item_count} total_bytes={total_bytes}");
                }
                ResponseResult::Pasted { id } => println!("pasted {id}"),
                ResponseResult::Pinned { id, pinned } => {
                    println!("id={id} pinned={pinned}");
                }
                ResponseResult::Empty => println!("ok"),
            }
            Ok(())
        }
    }
}

fn install_autostart() -> Result<()> {
    #[cfg(windows)]
    {
        let auto = clipvault_platform_windows::WindowsAutostart::default();
        auto.install()
            .map_err(|err| anyhow::anyhow!(err.to_string()))?;
        println!("installed Windows autostart (HKCU Run\\ClipVault)");
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        let auto = clipvault_platform_linux::LinuxAutostart::default();
        auto.install()
            .map_err(|err| anyhow::anyhow!(err.to_string()))?;
        println!("installed Linux autostart (XDG desktop + systemd --user unit)");
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        bail!("install-autostart is not supported on this platform");
    }
}

fn uninstall_autostart() -> Result<()> {
    #[cfg(windows)]
    {
        let auto = clipvault_platform_windows::WindowsAutostart::default();
        auto.uninstall()
            .map_err(|err| anyhow::anyhow!(err.to_string()))?;
        println!("removed Windows autostart");
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        let auto = clipvault_platform_linux::LinuxAutostart::default();
        auto.uninstall()
            .map_err(|err| anyhow::anyhow!(err.to_string()))?;
        println!("removed Linux autostart");
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        bail!("uninstall-autostart is not supported on this platform");
    }
}
