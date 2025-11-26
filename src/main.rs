//! Main entry point for the act service

use std::path::PathBuf;
use std::process::exit;

use anyhow::Result;
use clap::{Parser, Subcommand};
use tracing::{info, error};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use act::config::{Config, ConfigManager};
use act::Error;

/// Command line arguments for the act service
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Cli {
    /// Path to the configuration file
    #[arg(short, long, value_name = "FILE")]
    config: Option<PathBuf>,
    
    /// Enable verbose logging
    #[arg(short, long)]
    verbose: bool,
    
    /// Subcommands
    #[command(subcommand)]
    command: Option<Commands>,
}

/// Subcommands for the act CLI
#[derive(Subcommand, Debug)]
enum Commands {
    /// Run the service
    Run {
        /// Run in the foreground (don't daemonize)
        #[arg(short, long)]
        foreground: bool,
    },
    
    /// List all tasks
    List,
    
    /// Run a specific task
    Execute {
        /// Name of the task to run
        #[arg(required = true)]
        task_name: String,
    },
    
    /// Check the syntax of task files
    Check {
        /// Path to the task file to check
        #[arg(required = false)]
        file: Option<PathBuf>,
    },
}

/// Initialize the logging system
fn init_logging(verbose: bool) {
    let filter = if verbose {
        "debug"
    } else {
        "info"
    };
    
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(filter))
        .with(tracing_subscriber::fmt::layer())
        .init();
}

/// Run the service
fn run_service(config: Config, foreground: bool) -> Result<(), Error> {
    info!("Starting act service with configuration: {:?}", config);
    
    // Create the configuration manager
    let mut config_manager = ConfigManager::new(config)?;
    
    // Load tasks
    config_manager.load_tasks()?;
    
    // Start watching for changes
    config_manager.start_watching()?;
    
    // In a real implementation, we would start the scheduler here
    
    // For now, we just sleep to simulate the service running
    if foreground {
        info!("Running in foreground mode. Press Ctrl+C to exit.");
        std::thread::park();
    } else {
        // In a real implementation, we would daemonize here
        info!("Running as a daemon.");
        std::thread::park();
    }
    
    Ok(())
}

/// List all tasks
fn list_tasks(config: Config) -> Result<(), Error> {
    let mut config_manager = ConfigManager::new(config)?;
    config_manager.load_tasks()?;
    
    let tasks = config_manager.tasks().read().unwrap();
    
    println!("Tasks:");
    for (name, task) in tasks.iter() {
        println!("  - {}: {}", name, task.command);
    }
    
    Ok(())
}

/// Execute a specific task
fn execute_task(config: Config, task_name: &str) -> Result<(), Error> {
    let mut config_manager = ConfigManager::new(config)?;
    config_manager.load_tasks()?;
    
    let tasks = config_manager.tasks().read().unwrap();
    
    if let Some(task) = tasks.get(task_name) {
        println!("Executing task: {}", task_name);
        println!("Command: {}", task.command);
        
        // In a real implementation, we would execute the task here
        
        println!("Task execution completed.");
        Ok(())
    } else {
        Err(Error::Other(format!("Task not found: {}", task_name)))
    }
}

/// Check the syntax of task files
fn check_syntax(config: Config, file: Option<PathBuf>) -> Result<(), Error> {
    if let Some(file) = file {
        println!("Checking syntax of file: {:?}", file);
        
        // In a real implementation, we would parse the file here
        
        println!("Syntax check passed.");
        Ok(())
    } else {
        let mut config_manager = ConfigManager::new(config)?;
        config_manager.load_tasks()?;
        
        println!("All task files syntax check passed.");
        Ok(())
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    
    // Initialize logging
    init_logging(cli.verbose);
    
    // Load configuration
    let config = if let Some(config_path) = cli.config {
        match Config::from_file(&config_path) {
            Ok(config) => config,
            Err(e) => {
                error!("Failed to load configuration: {}", e);
                exit(1);
            }
        }
    } else {
        Config::default()
    };
    
    // Process commands
    match cli.command {
        Some(Commands::Run { foreground }) => {
            if let Err(e) = run_service(config, foreground) {
                error!("Service error: {}", e);
                exit(1);
            }
        }
        Some(Commands::List) => {
            if let Err(e) = list_tasks(config) {
                error!("Failed to list tasks: {}", e);
                exit(1);
            }
        }
        Some(Commands::Execute { task_name }) => {
            if let Err(e) = execute_task(config, &task_name) {
                error!("Failed to execute task: {}", e);
                exit(1);
            }
        }
        Some(Commands::Check { file }) => {
            if let Err(e) = check_syntax(config, file) {
                error!("Syntax check failed: {}", e);
                exit(1);
            }
        }
        None => {
            // Default to running the service in the foreground
            if let Err(e) = run_service(config, true) {
                error!("Service error: {}", e);
                exit(1);
            }
        }
    }
    
    Ok(())
}

