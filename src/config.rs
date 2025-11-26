//! Configuration management for the act service
//!
//! This module handles loading and watching task configuration files
//! from the user's configuration directory.

use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use anyhow::Result;
use dirs::config_dir;
use notify::{Watcher, RecursiveMode, Event};
use serde::{Serialize, Deserialize};
use tracing::{info, warn, error};

use crate::error::{Error, config_err};
use crate::parser::Task;

/// Configuration for the act service
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Directory containing task definition files
    pub task_dir: PathBuf,
    
    /// Log directory
    pub log_dir: Option<PathBuf>,
    
    /// State directory for persisting task state
    pub state_dir: Option<PathBuf>,
    
    /// Maximum number of concurrent tasks
    pub max_concurrent_tasks: usize,
    
    /// Default retry count for failed tasks
    pub default_retry_count: usize,
}

impl Default for Config {
    fn default() -> Self {
        let mut task_dir = config_dir().unwrap_or_else(|| PathBuf::from("~/.config"));
        task_dir.push("act");
        
        Self {
            task_dir,
            log_dir: None,
            state_dir: None,
            max_concurrent_tasks: 5,
            default_retry_count: 3,
        }
    }
}

impl Config {
    /// Create a new configuration with default values
    pub fn new() -> Self {
        Self::default()
    }
    
    /// Load configuration from a file
    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self, Error> {
        let config_file = std::fs::read_to_string(path)
            .map_err(|e| config_err(format!("Failed to read config file: {}", e)))?;
            
        let config: Config = serde_json::from_str(&config_file)
            .map_err(|e| config_err(format!("Failed to parse config file: {}", e)))?;
            
        Ok(config)
    }
    
    /// Ensure the task directory exists
    pub fn ensure_task_dir(&self) -> Result<(), Error> {
        if !self.task_dir.exists() {
            std::fs::create_dir_all(&self.task_dir)
                .map_err(|e| config_err(format!("Failed to create task directory: {}", e)))?;
        }
        Ok(())
    }
}

/// Configuration manager that handles loading and watching task files
pub struct ConfigManager {
    /// Service configuration
    pub config: Config,
    
    /// Loaded tasks
    tasks: Arc<RwLock<HashMap<String, Task>>>,
    
    /// File watcher
    watcher: Option<notify::RecommendedWatcher>,
}

impl ConfigManager {
    /// Create a new configuration manager
    pub fn new(config: Config) -> Result<Self, Error> {
        Ok(Self {
            config,
            tasks: Arc::new(RwLock::new(HashMap::new())),
            watcher: None,
        })
    }
    
    /// Load all task files from the task directory
    pub fn load_tasks(&mut self) -> Result<(), Error> {
        self.config.ensure_task_dir()?;
        
        let entries = std::fs::read_dir(&self.config.task_dir)
            .map_err(|e| config_err(format!("Failed to read task directory: {}", e)))?;
            
        let mut tasks = self.tasks.write().unwrap();
        tasks.clear();
        
        // Process entries in alphabetical order
        let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
        entries.sort_by_key(|e| e.file_name());
        
        for entry in entries {
            let path = entry.path();
            if path.is_file() {
                match self.load_task_file(&path) {
                    Ok(file_tasks) => {
                        for (name, task) in file_tasks {
                            tasks.insert(name, task);
                        }
                    }
                    Err(e) => {
                        error!("Failed to load task file {:?}: {}", path, e);
                    }
                }
            }
        }
        
        info!("Loaded {} tasks", tasks.len());
        Ok(())
    }
    
    /// Load tasks from a single file
    fn load_task_file(&self, path: &Path) -> Result<HashMap<String, Task>, Error> {
        // This is a placeholder - actual parsing will be implemented in the parser module
        // For now, we just return an empty map
        Ok(HashMap::new())
    }
    
    /// Start watching the task directory for changes
    pub fn start_watching(&mut self) -> Result<(), Error> {
        let task_dir = self.config.task_dir.clone();
        let tasks = Arc::clone(&self.tasks);
        
        let mut watcher = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
            match res {
                Ok(event) => {
                    info!("File system event: {:?}", event);
                    // In a real implementation, we would reload the affected files
                    // For now, we just log the event
                }
                Err(e) => error!("Watch error: {:?}", e),
            }
        })
        .map_err(|e| config_err(format!("Failed to create file watcher: {}", e)))?;
        
        watcher.watch(&task_dir, RecursiveMode::NonRecursive)
            .map_err(|e| config_err(format!("Failed to watch task directory: {}", e)))?;
            
        self.watcher = Some(watcher);
        info!("Started watching task directory: {:?}", task_dir);
        
        Ok(())
    }
    
    /// Get a reference to the loaded tasks
    pub fn tasks(&self) -> Arc<RwLock<HashMap<String, Task>>> {
        Arc::clone(&self.tasks)
    }
}

