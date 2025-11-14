use super::ToolCommand;
use schemars::JsonSchema;
use serde::Deserialize;

/// Debug command that returns the answer to life, the universe, and everything.
pub struct TheAnswerTool;

#[derive(Debug, JsonSchema, Deserialize)]
pub struct TheAnswerParams {
    // Nothing.
}

impl ToolCommand for TheAnswerTool {
    type Params = TheAnswerParams;
    type Response = u32;
    type Error = ();

    const NAME: &'static str = "the_answer";
    const DESCRIPTION: &'static str = "Returns the answer to life, the universe, and everything.";

    async fn run(&self, _params: Self::Params) -> Result<Self::Response, Self::Error> {
        Ok(8675309) // just to make sure grok doesn't hallucinate
    }
}
