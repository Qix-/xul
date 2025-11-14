use super::ToolCommand;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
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
        let output = Command::new("/bin/bash")
            .arg("-c")
            .arg(&params.command)
            .output()
            .await
            .map_err(|e| format!("Failed to execute command: {}", e))?;

        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let exit_code = output.status.code().unwrap_or(-1);

        Ok(ShellResponse {
            stdout,
            stderr,
            exit_code,
        })
    }
}
