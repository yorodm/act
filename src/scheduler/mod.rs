//! Scheduler for the act service
//!
//! This module implements the scheduler that determines when tasks should run
//! based on their period and dependencies.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use tokio::sync::mpsc;
use tokio::time;
use tracing::{info, warn, error, debug};

use crate::config::Config;
use crate::error::{Error, scheduler_err};
use crate::parser::Task;
use crate::executor::Executor;

/// Status of a task
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskStatus {
    /// Task is waiting to be scheduled
    Waiting,
    
    /// Task is currently running
    Running,
    
    /// Task completed successfully
    Completed,
    
    /// Task failed
    Failed {
        /// Error message
        error: String,
        
        /// Number of retries attempted
        retries: usize,
    },
    
    /// Task is blocked by dependencies
    Blocked {
        /// Names of dependencies that are not yet completed
        dependencies: Vec<String>,
    },
}

/// Information about a scheduled task
#[derive(Debug, Clone)]
pub struct ScheduledTask {
    /// The task to run
    pub task: Task,
    
    /// Current status of the task
    pub status: TaskStatus,
    
    /// When the task was last run
    pub last_run: Option<Instant>,
    
    /// When the task is next scheduled to run
    pub next_run: Option<Instant>,
}

impl ScheduledTask {
    /// Create a new scheduled task
    pub fn new(task: Task) -> Self {
        let next_run = if task.period.is_some() {
            Some(Instant::now())
        } else {
            None
        };
        
        Self {
            task,
            status: TaskStatus::Waiting,
            last_run: None,
            next_run,
        }
    }
    
    /// Check if the task is ready to run
    pub fn is_ready(&self, now: Instant) -> bool {
        match &self.status {
            TaskStatus::Waiting => {
                if let Some(next_run) = self.next_run {
                    now >= next_run
                } else {
                    false
                }
            }
            TaskStatus::Failed { retries, .. } => {
                // If the task has failed but has retries left, it's ready to run again
                if let Some(retry_count) = self.task.retry_on_fail {
                    *retries < retry_count
                } else {
                    false
                }
            }
            _ => false,
        }
    }
    
    /// Update the next run time based on the task's period
    pub fn update_next_run(&mut self) {
        if let Some(period) = &self.task.period {
            let now = Instant::now();
            let duration = period.to_duration();
            
            // If the task has never run, schedule it now
            if self.last_run.is_none() {
                self.next_run = Some(now);
                return;
            }
            
            // Otherwise, schedule it based on the last run time
            if let Some(last_run) = self.last_run {
                self.next_run = Some(last_run + duration);
            }
        }
    }
}

/// Message sent to the scheduler
#[derive(Debug)]
pub enum SchedulerMessage {
    /// Run a specific task
    RunTask(String),
    
    /// Update task status
    UpdateStatus {
        /// Name of the task
        task_name: String,
        
        /// New status
        status: TaskStatus,
    },
    
    /// Reload tasks
    ReloadTasks,
    
    /// Shutdown the scheduler
    Shutdown,
}

/// The scheduler that manages task execution
pub struct Scheduler {
    /// Service configuration
    config: Config,
    
    /// Scheduled tasks
    tasks: Arc<RwLock<HashMap<String, ScheduledTask>>>,
    
    /// Task executor
    executor: Arc<Executor>,
    
    /// Channel for sending messages to the scheduler
    tx: mpsc::Sender<SchedulerMessage>,
    
    /// Channel for receiving messages
    rx: mpsc::Receiver<SchedulerMessage>,
}

impl Scheduler {
    /// Create a new scheduler
    pub fn new(config: Config, executor: Arc<Executor>) -> Self {
        let (tx, rx) = mpsc::channel(100);
        
        Self {
            config,
            tasks: Arc::new(RwLock::new(HashMap::new())),
            executor,
            tx,
            rx,
        }
    }
    
    /// Get a sender for sending messages to the scheduler
    pub fn sender(&self) -> mpsc::Sender<SchedulerMessage> {
        self.tx.clone()
    }
    
    /// Schedule tasks based on the provided task definitions
    pub fn schedule_tasks(&self, tasks: HashMap<String, Task>) -> Result<(), Error> {
        let mut scheduled_tasks = self.tasks.write().unwrap();
        scheduled_tasks.clear();
        
        for (name, task) in tasks {
            scheduled_tasks.insert(name.clone(), ScheduledTask::new(task));
        }
        
        // Resolve dependencies
        self.resolve_dependencies(&mut scheduled_tasks)?;
        
        Ok(())
    }
    
    /// Resolve task dependencies
    fn resolve_dependencies(&self, tasks: &mut HashMap<String, ScheduledTask>) -> Result<(), Error> {
        // Check for circular dependencies
        let mut visited = HashSet::new();
        let mut path = Vec::new();
        
        for name in tasks.keys() {
            if !visited.contains(name) {
                self.check_circular_dependencies(name, tasks, &mut visited, &mut path)?;
            }
        }
        
        // Update task status based on dependencies
        for task in tasks.values_mut() {
            if !task.task.depends_on.is_empty() {
                let missing_deps: Vec<String> = task.task.depends_on.iter()
                    .filter(|dep| !tasks.contains_key(*dep))
                    .cloned()
                    .collect();
                
                if !missing_deps.is_empty() {
                    task.status = TaskStatus::Blocked { dependencies: missing_deps };
                }
            }
        }
        
        Ok(())
    }
    
    /// Check for circular dependencies in the task graph
    fn check_circular_dependencies(
        &self,
        name: &str,
        tasks: &HashMap<String, ScheduledTask>,
        visited: &mut HashSet<String>,
        path: &mut Vec<String>,
    ) -> Result<(), Error> {
        if path.contains(&name.to_string()) {
            return Err(scheduler_err(format!(
                "Circular dependency detected: {}",
                path.join(" -> ") + " -> " + name
            )));
        }
        
        path.push(name.to_string());
        visited.insert(name.to_string());
        
        if let Some(task) = tasks.get(name) {
            for dep in &task.task.depends_on {
                if !visited.contains(dep) {
                    self.check_circular_dependencies(dep, tasks, visited, path)?;
                } else if path.contains(dep) {
                    return Err(scheduler_err(format!(
                        "Circular dependency detected: {}",
                        path.join(" -> ") + " -> " + dep
                    )));
                }
            }
        }
        
        path.pop();
        Ok(())
    }
    
    /// Run the scheduler
    pub async fn run(&mut self) -> Result<(), Error> {
        info!("Starting scheduler");
        
        // Start the main scheduling loop
        loop {
            tokio::select! {
                // Process incoming messages
                Some(msg) = self.rx.recv() => {
                    match msg {
                        SchedulerMessage::RunTask(name) => {
                            self.run_task(&name).await?;
                        }
                        SchedulerMessage::UpdateStatus { task_name, status } => {
                            self.update_task_status(&task_name, status).await?;
                        }
                        SchedulerMessage::ReloadTasks => {
                            // In a real implementation, we would reload tasks here
                            info!("Reloading tasks");
                        }
                        SchedulerMessage::Shutdown => {
                            info!("Shutting down scheduler");
                            break;
                        }
                    }
                }
                
                // Check for tasks that are ready to run
                _ = time::sleep(Duration::from_secs(1)) => {
                    self.check_ready_tasks().await?;
                }
            }
        }
        
        Ok(())
    }
    
    /// Check for tasks that are ready to run
    async fn check_ready_tasks(&self) -> Result<(), Error> {
        let now = Instant::now();
        let mut tasks_to_run = Vec::new();
        
        // Find tasks that are ready to run
        {
            let tasks = self.tasks.read().unwrap();
            
            for (name, task) in tasks.iter() {
                if task.is_ready(now) {
                    tasks_to_run.push(name.clone());
                }
            }
        }
        
        // Run the ready tasks
        for name in tasks_to_run {
            self.run_task(&name).await?;
        }
        
        Ok(())
    }
    
    /// Run a specific task
    async fn run_task(&self, name: &str) -> Result<(), Error> {
        let task = {
            let tasks = self.tasks.read().unwrap();
            
            if let Some(scheduled_task) = tasks.get(name) {
                scheduled_task.task.clone()
            } else {
                return Err(scheduler_err(format!("Task not found: {}", name)));
            }
        };
        
        // Update task status to Running
        self.update_task_status(name, TaskStatus::Running).await?;
        
        // Run the task
        let executor = Arc::clone(&self.executor);
        let task_name = name.to_string();
        let tx = self.tx.clone();
        
        tokio::spawn(async move {
            let result = executor.execute(&task).await;
            
            let status = match result {
                Ok(_) => TaskStatus::Completed,
                Err(e) => {
                    let error = e.to_string();
                    TaskStatus::Failed { error, retries: 0 }
                }
            };
            
            // Send a message to update the task status
            if let Err(e) = tx.send(SchedulerMessage::UpdateStatus {
                task_name: task_name.clone(),
                status,
            }).await {
                error!("Failed to send status update for task {}: {}", task_name, e);
            }
        });
        
        Ok(())
    }
    
    /// Update the status of a task
    async fn update_task_status(&self, name: &str, status: TaskStatus) -> Result<(), Error> {
        let mut tasks = self.tasks.write().unwrap();
        
        if let Some(task) = tasks.get_mut(name) {
            debug!("Updating task {} status: {:?}", name, status);
            
            // Update last_run if the task is transitioning to Completed or Failed
            if matches!(status, TaskStatus::Completed | TaskStatus::Failed { .. }) {
                task.last_run = Some(Instant::now());
                task.update_next_run();
            }
            
            task.status = status;
            
            // Check if any blocked tasks can now run
            if matches!(task.status, TaskStatus::Completed) {
                for (other_name, other_task) in tasks.iter_mut() {
                    if let TaskStatus::Blocked { dependencies } = &other_task.status {
                        if dependencies.contains(&name.to_string()) {
                            // Remove this dependency from the blocked list
                            let new_deps: Vec<String> = dependencies.iter()
                                .filter(|dep| *dep != name)
                                .cloned()
                                .collect();
                            
                            if new_deps.is_empty() {
                                other_task.status = TaskStatus::Waiting;
                            } else {
                                other_task.status = TaskStatus::Blocked { dependencies: new_deps };
                            }
                        }
                    }
                }
            }
            
            Ok(())
        } else {
            Err(scheduler_err(format!("Task not found: {}", name)))
        }
    }
}

