# Act - Task Scheduler Service

`act` is a task scheduler service that runs as a systemd service per user session and executes tasks on behalf of the user. Tasks are defined in files located in `~/.config/act/` using a custom DSL.

## Features

- Run tasks periodically (minutes, hours, days, weeks)
- Define task dependencies
- Retry failed tasks
- Ignore failures when needed
- Run as a systemd user service
- Command-line interface for managing tasks

## Task Definition DSL

Tasks are defined using a simple DSL. Here's an example:

```
# Defines three tasks. 
# One to be repeated every hour. 
# One to be executed daily.
# One that only executes as a dependency

task this_executes_hourly = {
   period = 1h;
   command = "nix-collect-garbage -d";
   retry_on_fail = 5;
}

task this_execute_daily = {
   period = 1d;
   command = "scp -r $SERVER:/home/$USER/data  ~/data";
   retry_on_fail = 3;
   depends_on = "this_is_a_dependency";
}

task this_is_a_dependency = {
  command = "rm -rf ~/data";
  ignore_fail = true
}
```

## Task Properties

- `period`: How often to run the task (e.g., `1h`, `2d`, `1w`)
- `command`: The command to execute
- `retry_on_fail`: Number of times to retry if the task fails
- `depends_on`: Name of a task that must complete before this task runs
- `ignore_fail`: Whether to ignore failures of this task
- `working_dir`: Working directory for the command (optional)
- `env`: Environment variables for the command (optional)

## Installation

```bash
# Build the project
cargo build --release

# Install the binary
cargo install --path .

# Create a systemd user service
act --install-service

# Start the service
systemctl --user start act
```

## Usage

```bash
# Run the service in the foreground
act run --foreground

# List all tasks
act list

# Execute a specific task
act execute task_name

# Check the syntax of task files
act check

# Check the syntax of a specific file
act check path/to/file.act
```

## Configuration

The service can be configured using a configuration file. By default, it looks for a file at `~/.config/act/config.json`. You can specify a different file using the `--config` option.

Example configuration:

```json
{
  "task_dir": "~/.config/act",
  "log_dir": "~/.local/share/act/logs",
  "state_dir": "~/.local/share/act/state",
  "max_concurrent_tasks": 5,
  "default_retry_count": 3
}
```

## Development

This project is built with Rust and uses the following libraries:

- `tokio` for async runtime
- `clap` for command-line argument parsing
- `serde` for serialization/deserialization
- `tracing` for logging
- `nom` and `pest` for parsing the DSL
- `systemd` for systemd integration

## License

This project is licensed under the MIT License - see the LICENSE file for details.

