use super::ToolCommand;
use schemars::JsonSchema;
use serde::Deserialize;

/// Sleeps for a specified number of seconds.
pub struct SleepTool;

#[derive(Debug, JsonSchema, Deserialize)]
pub struct SleepParams {
    /// Number of seconds to sleep.
    pub seconds: u64,
}

impl ToolCommand for SleepTool {
    type Params = SleepParams;
    type Response = ();
    type Error = ();

    const NAME: &'static str = "sleep";
    const DESCRIPTION: &'static str = "Sleeps for a specified number of seconds.";
    const SAFE: bool = true;

    async fn run(&self, params: Self::Params) -> Result<Self::Response, Self::Error> {
        log::info!("sleeping for {} seconds", params.seconds);
        tokio::time::sleep(std::time::Duration::from_secs(params.seconds)).await;
        Ok(())
    }
}
