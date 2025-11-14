use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::future::Future;
use std::io::Error as IoError;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

mod list_directory;
mod read_file;
mod shell;
mod sleep;
mod write_file;

pub use self::{
    list_directory::ListDirectoryTool, read_file::ReadFileTool, shell::ShellTool, sleep::SleepTool,
    write_file::WriteFileTool,
};

/// A trait representing a tool command that can be used by the Grok AI model.
pub trait ToolCommand {
    /// The type of parameters that this tool command accepts.
    type Params: for<'d> Deserialize<'d> + JsonSchema + Sized + Send + 'static;
    /// The type of response that this tool command returns.
    type Response: Serialize + Sized + Send + 'static;
    /// The error type that this tool command may return.
    type Error: Serialize + Sized + Send + 'static;
    /// The name of the tool command.
    const NAME: &'static str;
    /// A brief description of what the tool command does.
    const DESCRIPTION: &'static str;
    /// Whether or not this tool command is 'safe' to use.
    /// If false, requires the `--unleashed` flag to be enabled.
    const SAFE: bool = false;

    /// Runs the tool command with the given request and returns a response.
    fn run(
        &self,
        params: Self::Params,
    ) -> impl Future<Output = Result<Self::Response, Self::Error>> + Send + Sync;
}

/// A future for running the tool command.
struct ToolCommandFuture {
    #[expect(clippy::type_complexity)]
    inner: Pin<
        Box<
            dyn Future<Output = Result<String, Box<dyn std::error::Error + Send + Sync>>>
                + Send
                + 'static,
        >,
    >,
}

impl Future for ToolCommandFuture {
    type Output = Result<String, Box<dyn std::error::Error + Send + Sync>>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        unsafe { self.get_unchecked_mut().inner.as_mut().poll(cx) }
    }
}

/// A thin wrapper around a tool such that it can be stored in a dyn.
struct ToolWrapper<T: ToolCommand + Send + Sync + 'static> {
    inner: Arc<T>,
}

impl<T: ToolCommand + Send + Sync + 'static> ToolWrapperTrait for ToolWrapper<T> {
    fn name(&self) -> &str {
        T::NAME
    }

    fn description(&self) -> &str {
        T::DESCRIPTION
    }

    fn parameters_schema(&self) -> String {
        serde_json::to_string(&schemars::schema_for!(T::Params)).unwrap()
    }

    fn safe(&self) -> bool {
        T::SAFE
    }

    fn run(&self, params: &str) -> ToolCommandFuture {
        let params: T::Params = serde_json::from_str(params).unwrap();
        let inner = self.inner.clone();
        ToolCommandFuture {
            inner: Box::pin(async move {
                let fut = inner.run(params);
                match fut.await {
                    Ok(response) => serde_json::to_string(&response)
                        .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send + Sync>),
                    Err(error) => {
                        let json = serde_json::to_string(&error)
                            .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send + Sync>)?;
                        Err(Box::new(IoError::other(json))
                            as Box<dyn std::error::Error + Send + Sync>)
                    }
                }
            }),
        }
    }
}

/// A thin wrapper trait for tool commands to be stored as `dyn`s.
trait ToolWrapperTrait {
    /// Returns the name of the tool command.
    fn name(&self) -> &str;
    /// Returns the description of the tool command.
    fn description(&self) -> &str;
    /// Returns the JSON schema of the tool command's parameters.
    fn parameters_schema(&self) -> String;
    /// Whether or not this tool command is 'safe' to use.
    fn safe(&self) -> bool;

    /// Runs the tool command with the given request.
    fn run(&self, params: &str) -> ToolCommandFuture;
}

/// A toolbox (map of tools). Maintains a serializable list of tools.
#[derive(Default)]
pub struct ToolBox {
    tools: HashMap<String, Box<dyn ToolWrapperTrait + Send + Sync>>,
}

impl ToolBox {
    /// Adds a tool to the toolbox.
    ///
    /// # Panics
    /// Panics if a tool with the same name is already registered.
    pub fn register_tool<T: ToolCommand + Send + Sync + 'static>(&mut self, tool: T) {
        let r = self.tools.insert(
            T::NAME.to_string(),
            Box::new(ToolWrapper {
                inner: Arc::new(tool),
            }),
        );

        if r.is_some() {
            panic!("tool with name '{}' is already registered", T::NAME);
        }
    }

    /// Returns a list of all registered tools for use in a Grok request.
    ///
    /// Only pass `true` to `unleashed` in trusted environments, as
    /// this will include potentially unsafe tools.
    pub fn tools(&self, unleashed: bool) -> Vec<crate::grok_api::Tool> {
        self.tools
            .values()
            .filter(|tool| unleashed || tool.as_ref().safe())
            .map(|tool| crate::grok_api::Tool {
                tool: Some(crate::grok_api::tool::Tool::Function(
                    crate::grok_api::Function {
                        name: tool.name().to_string(),
                        description: tool.description().to_string(),
                        parameters: tool.parameters_schema(),
                        strict: false, // unused; just set to false
                    },
                )),
            })
            .collect()
    }

    /// Runs a tool given the tool call.
    pub async fn run_tool(
        &self,
        tool_call: &crate::grok_api::FunctionCall,
        unleashed: bool,
    ) -> crate::grok_api::Content {
        let tool = match self.tools.get(tool_call.name.as_str()).and_then(|t| {
            if unleashed || t.as_ref().safe() {
                Some(t)
            } else {
                log::warn!("tool attempted to run unsafe tool '{}' but agent not running in unleashed mode", tool_call.name);
                None
            }
        }) {
            Some(tool) => tool,
            None => {
                return crate::grok_api::Content {
                    content: Some(crate::grok_api::content::Content::Text(
                        serde_json::to_string(&ToolErrorResponse {
                            ok: false,
                            error: format!("tool '{}' not found", tool_call.name),
                        })
                        .unwrap(),
                    )),
                };
            }
        };

        let res = tool.run(tool_call.arguments.as_str()).await;

        crate::grok_api::Content {
            content: Some(crate::grok_api::content::Content::Text(match res {
                Ok(response) => format!("{{\"ok\": true, \"result\": {}}}", response),
                Err(e) => serde_json::to_string(&ToolErrorResponse {
                    ok: false,
                    error: e.to_string(),
                })
                .unwrap(),
            })),
        }
    }
}

#[derive(Serialize)]
struct ToolErrorResponse {
    ok: bool,
    error: String,
}
