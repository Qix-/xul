use super::ToolCommand;
use schemars::JsonSchema;
use serde::Deserialize;

/// Parameters for the [`LogDebugTool`].
#[derive(Debug, JsonSchema, Deserialize)]
pub struct LogDebugParams {
    /// The debug message to log.
    message: String,
}

/// Allows the agent to log debug messages to the `log` stream.
pub struct LogDebugTool;

impl ToolCommand for LogDebugTool {
    type Params = LogDebugParams;
    type Response = ();
    type Error = ();

    const NAME: &'static str = "log_debug";
    const DESCRIPTION: &'static str = "Logs a debug message to the log stream.";

    async fn run(&self, params: Self::Params) -> Result<Self::Response, Self::Error> {
        log::info!("[--> GROK] {}", params.message);
        Ok(())
    }
}
