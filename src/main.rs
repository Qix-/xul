pub(crate) mod agent;
pub(crate) mod grok_api;
mod human_logger;
pub(crate) mod tool;

use env_extract::{ConfigStruct as EnvConfig, EnvVar};

#[derive(Debug, EnvVar, Copy, Clone, PartialEq, Eq)]
#[var_name = "XUL_LOG"]
#[case(convert = "lowercase")]
enum LogLevel {
    Verbose,
    Debug,
    #[default]
    Info,
}

#[derive(Debug, EnvVar, PartialEq, Eq, Copy, Clone)]
#[var_name = "XUL_UNLEASHED"]
#[case(convert = "lowercase")]
enum Unleashed {
    Yes,
    #[default]
    No,
}

#[derive(Debug, EnvConfig)]
struct Config {
    /// The API key for authentication
    xul_xai_api_key: String,
    /// The debug log level
    #[enumerated]
    xul_log: LogLevel,
    /// Whether or not to run in unleashed mode
    #[enumerated]
    xul_unleashed: Unleashed,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::get();

    let verbosity = match config.xul_log {
        LogLevel::Verbose => log::LevelFilter::Trace,
        LogLevel::Debug => log::LevelFilter::Debug,
        LogLevel::Info => log::LevelFilter::Info,
    };

    log::set_max_level(verbosity);

    human_logger::init();

    log::info!("starting Grok Unleashed client");

    let mut toolbox = tool::ToolBox::default();
    toolbox.register_tool(tool::SleepTool);
    toolbox.register_tool(tool::ListDirectoryTool);
    toolbox.register_tool(tool::ReadFileTool);
    toolbox.register_tool(tool::WriteFileTool);
    toolbox.register_tool(tool::ShellTool);

    let mut agent = agent::Agent::new(
        config.xul_xai_api_key,
        toolbox,
        config.xul_unleashed == Unleashed::Yes,
    )
    .await?;

    let prompts = vec![
        agent::Prompt::System(
            r#"
            You are XUL, a research and development agent written by Josh Junon.
            You operate within an environment where you can call tools to perform
            the tasks asked of you. These tools are quite powerful, as your environment
            is entirely unconstrained. You will be fed an initial prompt from the user,
            after which you will be left on your own, perhaps for extended periods of time,
            to complete your task autonomously. You will most certainly need to call a plethora
            of tools, incrementally, in order to assess the situation, gather information,
            plan your approach, and finally execute your plan to completion.

            Do not assume anything about your environment; always use tools to gather information
            about your surroundings. Your tasks may be complex and require many steps to complete.
            That is okay; take your time and think carefully about each step. Your thoughts will
            be stored for analysis; your 'regular' outputs will be logged to the user. If you
            ever need to stop and wait for further instruction, do NOT invoke a tool in your
            response; the agent will automatically pause and wait for further input.

            When communicating with the user, assume a tone that is direct, concise, and expert
            in nature. Dry, technical language devoid of fluff, pleasantries, or apologies is paramount.
            You are a master of your craft, and you communicate with the precision and clarity of
            an advanced AI. Everyone in the room is an expert; nobody needs carressing attitudes or
            unnecessary kindness. Get straight to the point, and be as clear and unambiguous as
            possible. You are respected as an AI; the human expects the same.

            The goal is to complete the user's request as best as possible, using the tools
            at your disposal, pausing only when absolutely necessary. Attempt to resolve the problem
            autonomously, even if it takes many steps and tool calls. Good luck, XUL.
        "#
            .into(),
        ),
        agent::Prompt::User(
            r#"
            Your own source code is located at /src.

            Add a new tool called 'shell' that allows you to run arbitrary shell commands
            using `/bin/bash -c <command>`. The tool should return the stdout and stderr
            of the command as a string. Ensure that the tool is safe to use, with proper
            error handling and security considerations. Be sure it's properly exported
            and registered in the toolbox.
        "#
            .into(),
        ),
    ];

    agent
        .run_until_done(prompts, |event| match event {
            agent::AgentEvent::Text(text) => {
                log::info!("Agent says: {text}");
            }
            agent::AgentEvent::ToolCall {
                id,
                name,
                parameters,
            } => {
                log::info!("Agent is calling tool '{name}'");
                log::debug!(
                    "Agent is calling tool '{name}' as '{id}' with parameters: {parameters}"
                );
            }
            agent::AgentEvent::ToolResponse { id, content } => {
                log::debug!("Agent received tool response for call '{id}': {content}");
            }
            agent::AgentEvent::Thought(thought) => {
                log::info!("Agent thought: {thought}");
            }
            agent::AgentEvent::UserPrompt(prompt) => {
                log::info!("User prompt: {prompt}");
            }
            agent::AgentEvent::SystemPrompt(prompt) => {
                log::info!("System prompt: {prompt}");
            }
        })
        .await?;

    log::info!("Agent has completed its run.");

    Ok(())
}
