//! State management for the act service
//!
//! This module handles persisting task state across service restarts.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime};

use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Serialize, Deserialize};
use tracing::{info, warn, error};

use crate::error::{Error, state_err};
use crate::parser::Task;

/// Status of a task execution
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ExecutionStatus {
    /// Task completed successfully
    Success,
    
    /// Task failed
    Failure {
        /// Error message
        error: String,
    },
    
    /// Task was skipped
    Skipped {
        /// Reason for skipping
        reason: String,
    },
}

/// Record of a task execution
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionRecord {
    /// Name of the task
    pub task_name: String,
    
    /// When the task started
    pub start_time: DateTime<Utc>,
    
    /// When the task finished
    pub end_time: DateTime<Utc>,
    
    /// Status of the execution
    pub status: ExecutionStatus,
    
    /// Command that was executed
    pub command: String,
    
    /// Standard output
    pub stdout: Option<String>,
    
    /// Standard error
    pub stderr: Option<String>,
    
    /// Exit code
    pub exit_code: Option<i32>,
}

/// State of a task
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskState {
    /// Name of the task
    pub task_name: String,
    
    /// When the task was last run
    pub last_run: Option<DateTime<Utc>>,
    
    /// When the task is next scheduled to run
    pub next_run: Option<DateTime<Utc>>,
    
    /// Status of the last execution
    pub last_status: Option<ExecutionStatus>,
    
    /// Number of consecutive failures
    pub consecutive_failures: usize,
    
    /// Number of total executions
    pub total_executions: usize,
    
    /// Number of successful executions
    pub successful_executions: usize,
    
    /// Number of failed executions
    pub failed_executions: usize,
}

impl TaskState {
    /// Create a new task state
    pub fn new(task_name: String) -> Self {
        Self {
            task_name,
            last_run: None,
            next_run: None,
            last_status: None,
            consecutive_failures: 0,
            total_executions: 0,
            successful_executions: 0,
            failed_executions: 0,
        }
    }
    
    /// Update the state with a new execution record
    pub fn update(&mut self, record: &ExecutionRecord) {
        self.last_run = Some(record.end_time);
        self.total_executions += 1;
        
        match &record.status {
            ExecutionStatus::Success => {
                self.last_status = Some(ExecutionStatus::Success);
                self.consecutive_failures = 0;
                self.successful_executions += 1;
            }
            ExecutionStatus::Failure { error } => {
                self.last_status = Some(ExecutionStatus::Failure { error: error.clone() });
                self.consecutive_failures += 1;
                self.failed_executions += 1;
            }
            ExecutionStatus::Skipped { reason } => {
                self.last_status = Some(ExecutionStatus::Skipped { reason: reason.clone() });
                // Don't count skips as failures or successes
            }
        }
    }
}

/// Persistent state for the act service
#[derive(Debug, Serialize, Deserialize)]
pub struct PersistentState {
    /// State of all tasks
    pub tasks: HashMap<String, TaskState>,
    
    /// Execution history
    pub history: Vec<ExecutionRecord>,
    
    /// When the state was last saved
    pub last_saved: DateTime<Utc>,
}

impl PersistentState {
    /// Create a new persistent state
    pub fn new() -> Self {
        Self {
            tasks: HashMap::new(),
            history: Vec::new(),
            last_saved: Utc::now(),
        }
    }
    
    /// Load state from a file
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, Error> {
        let file = std::fs::File::open(path)
            .map_err(|e| state_err(format!("Failed to open state file: {}", e)))?;
            
        let state: PersistentState = serde_json::from_reader(file)
            .map_err(|e| state_err(format!("Failed to parse state file: {}", e)))?;
            
        Ok(state)
    }
    
    /// Save state to a file
    pub fn save<P: AsRef<Path>>(&mut self, path: P) -> Result<(), Error> {
        self.last_saved = Utc::now();
        
        let file = std::fs::File::create(path)
            .map_err(|e| state_err(format!("Failed to create state file: {}", e)))?;
            
        serde_json::to_writer_pretty(file, self)
            .map_err(|e| state_err(format!("Failed to write state file: {}", e)))?;
            
        Ok(())
    }
    
    /// Add an execution record
    pub fn add_record(&mut self, record: ExecutionRecord) {
        // Update task state
        let task_name = record.task_name.clone();
        let task_state = self.tasks.entry(task_name.clone()).or_insert_with(|| TaskState::new(task_name));
        task_state.update(&record);
        
        // Add to history
        self.history.push(record);
        
        // Limit history size
        if self.history.len() > 1000 {
            self.history.remove(0);
        }
    }
}

/// State manager for the act service
pub struct StateManager {
    /// Path to the state file
    state_file: PathBuf,
    
    /// Current state
    state: Arc<RwLock<PersistentState>>,
    
    /// Whether the state has been modified since last save
    modified: Arc<RwLock<bool>>,
}

impl StateManager {
    /// Create a new state manager
    pub fn new<P: AsRef<Path>>(state_dir: P) -> Result<Self, Error> {
        let state_dir = state_dir.as_ref();
        
        // Create the state directory if it doesn't exist
        if !state_dir.exists() {
            std::fs::create_dir_all(state_dir)
                .map_err(|e| state_err(format!("Failed to create state directory: {}", e)))?;
        }
        
        let state_file = state_dir.join("act-state.json");
        
        // Load existing state or create a new one
        let state = if state_file.exists() {
            match PersistentState::load(&state_file) {
                Ok(state) => state,
                Err(e) => {
                    warn!("Failed to load state file: {}", e);
                    warn!("Creating a new state file");
                    PersistentState::new()
                }
            }
        } else {
            PersistentState::new()
        };
        
        Ok(Self {
            state_file,
            state: Arc::new(RwLock::new(state)),
            modified: Arc::new(RwLock::new(false)),
        })
    }
    
    /// Get a reference to the current state
    pub fn state(&self) -> Arc<RwLock<PersistentState>> {
        Arc::clone(&self.state)
    }
    
    /// Add an execution record
    pub fn add_record(&self, record: ExecutionRecord) {
        let mut state = self.state.write().unwrap();
        state.add_record(record);
        
        let mut modified = self.modified.write().unwrap();
        *modified = true;
    }
    
    /// Save the state to disk
    pub fn save(&self) -> Result<(), Error> {
        let mut modified = self.modified.write().unwrap();
        
        if *modified {
            let mut state = self.state.write().unwrap();
            state.save(&self.state_file)?;
            *modified = false;
            info!("Saved state to {:?}", self.state_file);
        }
        
        Ok(())
    }
    
    /// Start a background task to periodically save the state
    pub async fn start_auto_save(&self, interval: Duration) -> Result<(), Error> {
        let state_manager = self.clone();
        
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(interval);
            
            loop {
                interval.tick().await;
                
                if let Err(e) = state_manager.save() {
                    error!("Failed to auto-save state: {}", e);
                }
            }
        });
        
        Ok(())
    }
}

impl Clone for StateManager {
    fn clone(&self) -> Self {
        Self {
            state_file: self.state_file.clone(),
            state: Arc::clone(&self.state),
            modified: Arc::clone(&self.modified),
        }
    }
}

