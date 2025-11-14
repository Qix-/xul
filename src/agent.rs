use crate::{
    grok_api::{
        Content, GetCompletionsRequest, Message, MessageRole, chat_client::ChatClient,
        content::Content as InnerContent, tool_call::Tool,
    },
    tool::ToolBox,
};
use tonic::{
    Request, Status,
    metadata::MetadataValue,
    service::{Interceptor, interceptor::InterceptedService},
    transport::{Channel, ClientTlsConfig},
};

/// High level agent instance.
pub struct Agent {
    /// The toolbox of tools available to the agent
    tool_box: ToolBox,
    /// Last used conversation ID
    ///
    /// If None, no response has been received yet.
    conversation_id: Option<String>,
    /// The gRPC chat client
    chat_client: ChatClient<InterceptedService<Channel, AuthInterceptor>>,
    /// Whether or not the agent can execute unsafe tools
    unleashed: bool,
    /// The model to use
    model: String,
}

struct AuthInterceptor {
    api_key: String,
}

impl Interceptor for AuthInterceptor {
    fn call(&mut self, mut req: Request<()>) -> Result<Request<()>, Status> {
        let token = MetadataValue::try_from(&format!("Bearer {}", self.api_key)).map_err(|e| {
            Status::invalid_argument(format!("Failed to create metadata value: {}", e))
        })?;

        req.metadata_mut().insert("authorization", token);

        Ok(req)
    }
}

impl Agent {
    /// Creates a new agent instance.
    ///
    /// Each agent instance has its own context, and is effectively
    /// its own session.
    pub async fn new(
        api_key: String,
        tool_box: ToolBox,
        unleashed: bool,
        model: String,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let channel = Channel::from_static("https://api.x.ai")
            .user_agent(format!(
                "grok-unleashed/{} github/qix-",
                env!("CARGO_PKG_VERSION")
            ))?
            .tls_config(ClientTlsConfig::new().with_native_roots())?
            .connect()
            .await?;

        let chat_client = ChatClient::with_interceptor(channel, AuthInterceptor { api_key })
            .max_encoding_message_size(1024 * 1024)
            .max_decoding_message_size(128 * 1024 * 1024);

        Ok(Self {
            tool_box,
            conversation_id: None,
            chat_client,
            unleashed,
            model,
        })
    }

    /// Runs the agent until it produces no more tool calls.
    ///
    /// Takes a vector of messages as input prompt.
    pub async fn run_until_done<F>(
        &mut self,
        prompts: impl AsRef<[Prompt]>,
        mut on_event: F,
    ) -> Result<(), Box<dyn std::error::Error>>
    where
        F: FnMut(AgentEvent),
    {
        if !prompts
            .as_ref()
            .iter()
            .any(|p| matches!(p, Prompt::User(_)))
        {
            return Err("at least one user prompt must be provided".into());
        }

        let mut request = Some(GetCompletionsRequest {
            model: self.model.clone(),
            messages: {
                let mut prompt_messages = vec![];

                for prompt in prompts.as_ref() {
                    match prompt {
                        Prompt::User(text) => {
                            on_event(AgentEvent::UserPrompt(text.clone()));

                            prompt_messages.push(Message {
                                role: MessageRole::RoleUser.into(),
                                content: vec![Content {
                                    content: Some(InnerContent::Text(text.clone())),
                                }],
                                ..Default::default()
                            })
                        }
                        Prompt::System(text) => {
                            on_event(AgentEvent::SystemPrompt(text.clone()));

                            prompt_messages.push(Message {
                                role: MessageRole::RoleSystem.into(),
                                content: vec![Content {
                                    content: Some(InnerContent::Text(text.clone())),
                                }],
                                ..Default::default()
                            });
                        }
                    }
                }

                prompt_messages
            },
            tools: self.tool_box.tools(self.unleashed),
            parallel_tool_calls: true,
            previous_response_id: self.conversation_id.clone().unwrap_or_default(),
            use_encrypted_content: false,
            store_messages: true,
            ..Default::default()
        });

        loop {
            log::info!("sending request to XUL");
            log::debug!("sending request to chat API: {:?}", request);

            let result = self
                .chat_client
                .get_completion(Request::new(
                    request.take().expect("request should be present"),
                ))
                .await?;

            let mut response = result.into_inner();
            log::info!("received response from XUL");
            log::debug!("received response from chat API: {}", response.id);
            self.conversation_id = Some(response.id.clone());

            let mut next_request = GetCompletionsRequest {
                model: self.model.clone(),
                messages: vec![],
                tools: self.tool_box.tools(self.unleashed),
                parallel_tool_calls: true,
                previous_response_id: self.conversation_id.clone().unwrap_or_default(),
                use_encrypted_content: false,
                store_messages: true,
                ..Default::default()
            };

            let mut did_perform_tool_call = false;

            for output in response.outputs.iter_mut() {
                if let Some(message) = &mut output.message {
                    if !message.reasoning_content.is_empty() {
                        on_event(AgentEvent::Thought(std::mem::replace(
                            &mut message.reasoning_content.clone(),
                            "".into(),
                        )));
                    }

                    if !message.content.is_empty() {
                        on_event(AgentEvent::Text(std::mem::replace(
                            &mut message.content,
                            "".into(),
                        )));
                    }

                    if !message.tool_calls.is_empty() {
                        log::info!("{} tool runs requested", message.tool_calls.len());
                    }

                    for tool_call in message.tool_calls.iter() {
                        if let Some(Tool::Function(tool)) = &tool_call.tool {
                            let id = tool_call.id.clone();
                            let name = tool.name.clone();
                            let parameters = tool.arguments.clone();

                            on_event(AgentEvent::ToolCall {
                                id: id.clone(),
                                name: name.clone(),
                                parameters: parameters.clone(),
                            });

                            let content = self.tool_box.run_tool(tool, self.unleashed).await;

                            on_event(AgentEvent::ToolResponse {
                                id: id.clone(),
                                content: content.content.as_ref().map(|c| {
                                    let InnerContent::Text(t) = c else {
                                        log::warn!("tool response content is not text; other types are not supported yet");
                                        return "".into();
                                    };

                                    t.clone()
                                }).unwrap_or_default(),
                            });

                            did_perform_tool_call = true;
                            next_request.messages.push(Message {
                                role: MessageRole::RoleTool.into(),
                                content: vec![content],
                                tool_call_id: id,
                                ..Default::default()
                            });
                        }
                    }
                }
            }

            if !did_perform_tool_call {
                log::debug!("no tool calls to respond to, exiting");
                break;
            }

            request = Some(next_request);
        }

        Ok(())
    }
}

/// A set of prompt types that can be fed to the agent.
#[derive(Debug)]
pub enum Prompt {
    /// A normal user prompt.
    User(String),
    /// A system prompt. Note that these should only be
    /// provided at the start of a conversation.
    System(String),
}

/// A textual response from the agent.
pub enum AgentEvent {
    /// A normal text response.
    Text(String),
    /// A tool invocation.
    ToolCall {
        /// The ID of the tool call.
        id: String,
        /// The name of the tool to call.
        name: String,
        /// The parameters passed to the tool, as a JSON string.
        parameters: String,
    },
    /// A response from the tool call
    ToolResponse {
        /// The ID of the tool call this is a response to.
        id: String,
        /// The content of the tool response.
        content: String,
    },
    /// Any 'thoughts' or reasoning the agent performs.
    Thought(String),
    /// When a system prompt is sent.
    SystemPrompt(String),
    /// When a user prompt is sent.
    UserPrompt(String),
}
