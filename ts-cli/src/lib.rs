//! timeshell CLI - a time manipulation shell for development.
//!
//! Launch a shell where all processes see a fake system time.

mod commands;
mod error;
mod session;
mod parse;

pub use error::Result;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "ts")]
#[command(about = "A time manipulation shell for development")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Start time for the shell (e.g., 'YYYY-MM-DD HH:MM:SS', 'YYYY-MM-DD', '+1d')
    #[arg(value_name = "DATETIME")]
    datetime: Option<String>,

    /// Freeze time (static mode) - time will not advance
    #[arg(short, long)]
    r#static: bool,

    /// Run a command instead of starting an interactive shell
    #[arg(short = 'c', long = "command")]
    run_command: Option<String>,
}

#[derive(Subcommand)]
enum Commands {
    /// Open interactive TUI to select a new time
    Jump,

    /// Set the fake time directly
    Set {
        /// New time to set
        datetime: String,
    },

    /// Print the current fake time
    Now,

    /// Show session status
    Status,

    /// Attach to an existing timeshell session
    Attach,
}

pub fn run() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::Jump) => commands::jump(),
        Some(Commands::Set { datetime }) => commands::set(&datetime),
        Some(Commands::Now) => commands::now(),
        Some(Commands::Status) => commands::status(),
        Some(Commands::Attach) => commands::attach(),
        None => {
            if let Some(datetime) = cli.datetime {
                commands::start_shell(&datetime, cli.r#static, cli.run_command.as_deref())
            } else {
                if commands::check_and_offer_attach()? {
                    Ok(())
                } else {
                    use clap::CommandFactory;
                    Cli::command().print_help()?;
                    println!();
                    Ok(())
                }
            }
        }
    }
}
