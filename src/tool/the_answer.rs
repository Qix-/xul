use super::ToolCommand;
use schemars::JsonSchema;
use serde::Deserialize;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Debug command that returns the answer to life, the universe, and everything.
#[derive(Default)]
pub struct TheAnswerTool {
    counter: AtomicU32,
}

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
        let counter = self.counter.fetch_add(1, Relaxed);
        if counter >= 7 { Ok(42) } else { Ok(8675309) }
    }
}
