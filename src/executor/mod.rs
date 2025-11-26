//! Task executor for the act service
//!
//! This module implements the executor that runs tasks and handles
//! retries and failures.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;

use tokio::process::Command;
use tracing::{info, warn, error, debug};

use crate::error::{Error, execution_err};
use crate::parser::Task;

/// Result of a task execution
#[derive(Debug, Clone)]
pub struct ExecutionResult {
    /// Exit code of the command
    pub exit_code: Option<i32>,
    
    /// Standard output
    pub stdout: String,
    
    /// Standard error
    pub stderr: String,
    
    /// Whether the execution was successful
    pub success: bool,
}

/// The executor that runs tasks
pub struct Executor {
    /// Maximum number of concurrent tasks
    max_concurrent: usize,
    
    /// Default number of retries for failed tasks
    default_retries: usize,
    
    /// Log directory
    log_dir: Option<PathBuf>,
}

impl Executor {
    /// Create a new executor
    pub fn new(max_concurrent: usize, default_retries: usize, log_dir: Option<PathBuf>) -> Self {
        Self {
            max_concurrent,
            default_retries,
            log_dir,
        }
    }
    
    /// Execute a task
    pub async fn execute(&self, task: &Task) -> Result<ExecutionResult, Error> {
        info!("Executing task: {}", task.name);
        debug!("Command: {}", task.command);
        
        // Prepare the command
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(&task.command);
        
        // Set working directory if specified
        if let Some(dir) = &task.working_dir {
            cmd.current_dir(dir);
        }
        
        // Set environment variables
        for (key, value) in &task.env {
            cmd.env(key, value);
        }
        
        // Capture output
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());
        
        // Run the command
        let output = cmd.output().await
            .map_err(|e| execution_err(format!("Failed to execute command: {}", e)))?;
        
        // Process the result
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let success = output.status.success();
        
        if !stdout.is_empty() {
            debug!("Task {} stdout: {}", task.name, stdout);
        }
        
        if !stderr.is_empty() {
            debug!("Task {} stderr: {}", task.name, stderr);
        }
        
        let result = ExecutionResult {
            exit_code: output.status.code(),
            stdout,
            stderr,
            success,
        };
        
        // Log the result
        if success {
            info!("Task {} completed successfully", task.name);
        } else {
            warn!("Task {} failed with exit code {:?}", task.name, result.exit_code);
            
            // If ignore_fail is set, treat as success
            if task.ignore_fail {
                info!("Ignoring failure for task {}", task.name);
                return Ok(result);
            }
            
            return Err(execution_err(format!(
                "Task {} failed with exit code {:?}",
                task.name,
                result.exit_code
            )));
        }
        
        Ok(result)
    }
    
    /// Execute a task with retries
    pub async fn execute_with_retries(&self, task: &Task) -> Result<ExecutionResult, Error> {
        let retry_count = task.retry_on_fail.unwrap_or(self.default_retries);
        
        for attempt in 0..=retry_count {
            match self.execute(task).await {
                Ok(result) => return Ok(result),
                Err(e) => {
                    if attempt < retry_count {
                        warn!("Retry {}/{} for task {}: {}", 
                            attempt + 1, 
                            retry_count, 
                            task.name, 
                            e
                        );
                        
                        // Wait before retrying
                        tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
                    } else {
                        return Err(e);
                    }
                }
            }
        }
        
        // This should never be reached due to the loop above
        Err(execution_err(format!("Failed to execute task {} after {} retries", task.name, retry_count)))
    }
}

