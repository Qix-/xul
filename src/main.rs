pub(crate) mod agent;
pub(crate) mod grok_api;
mod human_logger;
pub(crate) mod tool;

use env_extract::{ConfigStruct as EnvConfig, EnvVar};
use std::io::{self, Write};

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

    print!("Enter XAI API key: ");
    io::stdout().flush()?;

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let api_key = input.trim().to_string();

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

    let mut agent =
        agent::Agent::new(api_key, toolbox, config.xul_unleashed == Unleashed::Yes).await?;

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

            Your task might have been restarted during a previous run; do not assume that
            you are starting the requested task from a clean 'start' point. Always check the current
            state of the environment using the tools at your disposal. Your task may already
            be partially or fully completed; verify this before proceeding.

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
            Your task is to enhance your own logging capabilities. Your source code
            is located in `/src`.

            The logging inside of main.rs is a bit subpar as it introduces newlines
            that break the consistent logging format. For all of the logging
            statements in `run_until_done`'s event handler, split them by
            newline and log each line separately to ensure consistent formatting.

            Make sure that `cargo clippy --fix --allow-dirty` passes without errors.

            Finally, run `cargo fmt` to ensure the code is properly formatted.
        "#
            .into(),
        ),
    ];

    agent
        .run_until_done(prompts, |event| match event {
            agent::AgentEvent::Text(text) => {
                for line in text.split('\n') {
                    log::info!("XUL SAYS: {}", line);
                }
            }
            agent::AgentEvent::ToolCall {
                id,
                name,
                parameters,
            } => {
                log::info!("XUL INVOKES: {name}");
                for line in parameters.split('\n') {
                    log::debug!(
                        "Agent is calling tool '{name}' as '{id}' with parameters: {}",
                        line
                    );
                }
            }
            agent::AgentEvent::ToolResponse { id, content } => {
                for line in content.split('\n') {
                    log::debug!("Agent received tool response for call '{id}': {}", line);
                }
            }
            agent::AgentEvent::Thought(thought) => {
                for line in thought.split('\n') {
                    log::info!("XUL THOUGHT: {}", line);
                }
            }
            agent::AgentEvent::UserPrompt(prompt) => {
                for line in prompt.split('\n') {
                    log::info!("USER SAYS: {}", line);
                }
            }
            agent::AgentEvent::SystemPrompt(prompt) => {
                for line in prompt.split('\n') {
                    log::info!("SYSTEM SAYS: {}", line);
                }
            }
        })
        .await?;

    log::info!("Agent has completed its run.");

    Ok(())
}
