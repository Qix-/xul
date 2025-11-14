use super::ToolCommand;
use schemars::JsonSchema;
use serde::Deserialize;

/// Reads the contents of a file.
pub struct ReadFileTool;

#[derive(Debug, JsonSchema, Deserialize)]
pub struct ReadFileParams {
    /// The file path to read.
    pub path: String,
}

impl ToolCommand for ReadFileTool {
    type Params = ReadFileParams;
    type Response = String;
    type Error = String;

    const NAME: &'static str = "read_file";
    const DESCRIPTION: &'static str = r#"Reads the contents of a file as a utf-8 string."#;

    async fn run(&self, params: Self::Params) -> Result<Self::Response, Self::Error> {
        let contents = match tokio::fs::read(&params.path).await {
            Ok(c) => {
                log::info!("read {} bytes from file {}", c.len(), params.path);
                c
            }
            Err(e) => {
                log::error!("failed to read file {}: {}", params.path, e);
                return Err(format!("failed to read file: {}", e));
            }
        };

        match String::from_utf8(contents) {
            Ok(s) => Ok(s),
            Err(e) => {
                log::error!("file {} is not valid utf-8: {}", params.path, e);
                Err("file is not valid utf-8".to_string())
            }
        }
    }
}
