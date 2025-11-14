use super::ToolCommand;
use schemars::JsonSchema;
use serde::Deserialize;

/// Writes the given content to the specified file path.
pub struct WriteFileTool;

#[derive(Debug, JsonSchema, Deserialize)]
pub struct WriteFileParams {
    /// The file path to write to.
    pub path: String,
    /// The content to write to the file.
    pub content: String,
}

impl ToolCommand for WriteFileTool {
    type Params = WriteFileParams;
    type Response = ();
    type Error = String;

    const NAME: &'static str = "write_file";
    const DESCRIPTION: &'static str =
        r#"Writes the given content to the specified file path as utf-8."#;

    async fn run(&self, params: Self::Params) -> Result<Self::Response, Self::Error> {
        match tokio::fs::write(&params.path, params.content.as_bytes()).await {
            Ok(_) => {
                log::info!(
                    "wrote {} bytes to file {}",
                    params.content.len(),
                    params.path
                );
                Ok(())
            }
            Err(e) => {
                log::error!("failed to write file {}: {}", params.path, e);
                Err(format!("failed to write file: {}", e))
            }
        }
    }
}
