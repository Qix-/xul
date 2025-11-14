use super::ToolCommand;
use schemars::JsonSchema;
use serde::Deserialize;

/// Lists files in a given directory. Always resolves against the CWD
/// of the agent process itself.
pub struct ListDirectoryTool;

#[derive(Debug, JsonSchema, Deserialize)]
pub struct ListDirectoryParams {
    /// The directory path to list.
    pub path: String,
}

impl ToolCommand for ListDirectoryTool {
    type Params = ListDirectoryParams;
    type Response = Vec<String>;
    type Error = String;

    const NAME: &'static str = "list_directory";
    const DESCRIPTION: &'static str = r#"
        Lists files in a given directory.
        Directories are indicated by a trailing slash."#;

    async fn run(&self, params: Self::Params) -> Result<Self::Response, Self::Error> {
        let mut entries = vec![];
        let read_dir = std::fs::read_dir(&params.path).map_err(|e| {
            log::error!("failed to read directory {}: {}", params.path, e);
            "failed to read directory".to_string()
        })?;

        for entry in read_dir {
            let entry = entry.map_err(|e| {
                log::error!("failed to read directory entry in {}: {}", params.path, e);
                "failed to read directory entry".to_string()
            })?;
            let file_name = entry.file_name().into_string().map_err(|_| {
                log::error!(
                    "failed to convert OsString to String for entry in {}",
                    params.path
                );
                "failed to convert file name to string".to_string()
            })?;

            // If it's a directory, append a slash to the name; otherwise just use the name as is.
            entries.push(if entry.path().is_dir() {
                format!("{}/", file_name)
            } else {
                file_name
            });
        }

        log::info!(
            "found {} entries in directory {}",
            entries.len(),
            params.path
        );

        Ok(entries)
    }
}
