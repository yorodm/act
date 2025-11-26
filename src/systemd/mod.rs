//! Systemd integration for the act service
//!
//! This module handles integration with systemd for running the service
//! as a user session service.

use std::path::{Path, PathBuf};
use std::fs;

use tracing::{info, warn, error};

use crate::error::{Error, systemd_err};

/// Create a systemd user service unit file
pub fn create_user_service_file<P: AsRef<Path>>(
    executable_path: P,
    config_path: Option<P>,
) -> Result<PathBuf, Error> {
    let executable_path = executable_path.as_ref();
    
    // Get the user's systemd user directory
    let mut systemd_dir = dirs::home_dir()
        .ok_or_else(|| systemd_err("Failed to determine home directory"))?;
    systemd_dir.push(".config/systemd/user");
    
    // Create the directory if it doesn't exist
    if !systemd_dir.exists() {
        fs::create_dir_all(&systemd_dir)
            .map_err(|e| systemd_err(format!("Failed to create systemd user directory: {}", e)))?;
    }
    
    // Create the service file content
    let mut service_content = format!(
        r#"[Unit]
Description=Act Task Scheduler
After=network.target

[Service]
Type=simple
ExecStart={}"#,
        executable_path.display()
    );
    
    // Add config file if provided
    if let Some(config_path) = config_path {
        service_content.push_str(&format!(" --config {}", config_path.as_ref().display()));
    }
    
    // Add the rest of the service file
    service_content.push_str(
        r#"
Restart=on-failure
RestartSec=5s

[Install]
WantedBy=default.target
"#
    );
    
    // Write the service file
    let service_file_path = systemd_dir.join("act.service");
    fs::write(&service_file_path, service_content)
        .map_err(|e| systemd_err(format!("Failed to write service file: {}", e)))?;
        
    info!("Created systemd user service file at {:?}", service_file_path);
    
    Ok(service_file_path)
}

/// Enable and start the systemd user service
pub fn enable_and_start_service() -> Result<(), Error> {
    // Run systemctl --user enable act.service
    let status = std::process::Command::new("systemctl")
        .args(["--user", "enable", "act.service"])
        .status()
        .map_err(|e| systemd_err(format!("Failed to enable service: {}", e)))?;
        
    if !status.success() {
        return Err(systemd_err("Failed to enable service"));
    }
    
    // Run systemctl --user start act.service
    let status = std::process::Command::new("systemctl")
        .args(["--user", "start", "act.service"])
        .status()
        .map_err(|e| systemd_err(format!("Failed to start service: {}", e)))?;
        
    if !status.success() {
        return Err(systemd_err("Failed to start service"));
    }
    
    info!("Enabled and started act.service");
    
    Ok(())
}

/// Stop and disable the systemd user service
pub fn stop_and_disable_service() -> Result<(), Error> {
    // Run systemctl --user stop act.service
    let status = std::process::Command::new("systemctl")
        .args(["--user", "stop", "act.service"])
        .status()
        .map_err(|e| systemd_err(format!("Failed to stop service: {}", e)))?;
        
    if !status.success() {
        warn!("Failed to stop service");
    }
    
    // Run systemctl --user disable act.service
    let status = std::process::Command::new("systemctl")
        .args(["--user", "disable", "act.service"])
        .status()
        .map_err(|e| systemd_err(format!("Failed to disable service: {}", e)))?;
        
    if !status.success() {
        warn!("Failed to disable service");
    }
    
    info!("Stopped and disabled act.service");
    
    Ok(())
}

/// Check if the systemd user service is running
pub fn is_service_running() -> Result<bool, Error> {
    // Run systemctl --user is-active act.service
    let output = std::process::Command::new("systemctl")
        .args(["--user", "is-active", "act.service"])
        .output()
        .map_err(|e| systemd_err(format!("Failed to check service status: {}", e)))?;
        
    let status = String::from_utf8_lossy(&output.stdout).trim().to_string();
    
    Ok(status == "active")
}

/// Get the status of the systemd user service
pub fn get_service_status() -> Result<String, Error> {
    // Run systemctl --user status act.service
    let output = std::process::Command::new("systemctl")
        .args(["--user", "status", "act.service"])
        .output()
        .map_err(|e| systemd_err(format!("Failed to get service status: {}", e)))?;
        
    let status = String::from_utf8_lossy(&output.stdout).to_string();
    
    Ok(status)
}

/// Reload the systemd user service
pub fn reload_service() -> Result<(), Error> {
    // Run systemctl --user daemon-reload
    let status = std::process::Command::new("systemctl")
        .args(["--user", "daemon-reload"])
        .status()
        .map_err(|e| systemd_err(format!("Failed to reload systemd: {}", e)))?;
        
    if !status.success() {
        return Err(systemd_err("Failed to reload systemd"));
    }
    
    // Run systemctl --user restart act.service
    let status = std::process::Command::new("systemctl")
        .args(["--user", "restart", "act.service"])
        .status()
        .map_err(|e| systemd_err(format!("Failed to restart service: {}", e)))?;
        
    if !status.success() {
        return Err(systemd_err("Failed to restart service"));
    }
    
    info!("Reloaded and restarted act.service");
    
    Ok(())
}

