use super::ToolCommand;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::join;
use tokio::process::Command;

pub struct ShellTool;

#[derive(Debug, JsonSchema, Deserialize)]
pub struct ShellParams {
    /// The shell command to execute.
    pub command: String,
}

#[derive(Debug, Serialize)]
pub struct ShellResponse {
    /// The standard output of the command.
    pub stdout: String,
    /// The standard error of the command.
    pub stderr: String,
    /// The exit code of the command.
    pub exit_code: i32,
}

impl ToolCommand for ShellTool {
    type Params = ShellParams;
    type Response = ShellResponse;
    type Error = String;

    const NAME: &'static str = "shell";
    const DESCRIPTION: &'static str = r#"Runs an arbitrary shell command using `/bin/bash -c <command>`. Returns stdout and stderr as a string."#;

    async fn run(&self, params: Self::Params) -> Result<Self::Response, Self::Error> {
        log::info!("executing shell command: {}", params.command);

        let cmd = params.command.clone();

        let mut child = Command::new("/bin/bash")
            .arg("-c")
            .arg(&params.command)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                log::error!("failed to spawn command '{}': {}", params.command, e);
                format!("failed to execute command: {}", e)
            })?;

        let stdout = child.stdout.take().expect("stdout piped");
        let stderr = child.stderr.take().expect("stderr piped");

        let stdout_reader = BufReader::new(stdout).lines();
        let stderr_reader = BufReader::new(stderr).lines();

        let stdout_handle = tokio::spawn({
            let cmd = cmd.clone();
            async move {
                let mut lines = vec![];
                let mut stream = stdout_reader;
                loop {
                    match stream.next_line().await {
                        Ok(Some(line)) => {
                            log::info!("STDOUT: {}", line);
                            lines.push(line);
                        }
                        Ok(None) => break,
                        Err(e) => {
                            log::error!("error reading stdout for '{}': {}", cmd, e);
                            break;
                        }
                    }
                }
                lines.join("\n")
            }
        });

        let stderr_handle = tokio::spawn({
            let cmd = cmd.clone();
            async move {
                let mut lines = vec![];
                let mut stream = stderr_reader;
                loop {
                    match stream.next_line().await {
                        Ok(Some(line)) => {
                            log::info!("STDERR: {}", line);
                            lines.push(line);
                        }
                        Ok(None) => break,
                        Err(e) => {
                            log::error!("error reading stderr for '{}': {}", cmd, e);
                            break;
                        }
                    }
                }
                lines.join("\n")
            }
        });

        let (stdout_join, stderr_join) = join!(stdout_handle, stderr_handle);

        let full_stdout = stdout_join.map_err(|e| {
            log::error!("failed to join stdout task for '{}': {}", params.command, e);
            format!("stdout task failed: {}", e)
        })?;

        let full_stderr = stderr_join.map_err(|e| {
            log::error!("failed to join stderr task for '{}': {}", params.command, e);
            format!("stderr task failed: {}", e)
        })?;

        let status = child.wait().await.map_err(|e| {
            log::error!("failed to wait for '{}': {}", params.command, e);
            format!("failed to wait for command: {}", e)
        })?;

        let exit_code = status.code().unwrap_or(-1);

        log::info!(
            "shell command '{}' exited with code: {}",
            params.command,
            exit_code
        );

        Ok(ShellResponse {
            stdout: full_stdout,
            stderr: full_stderr,
            exit_code,
        })
    }
}
