pub(crate) mod agent;
pub(crate) mod grok_api;
mod human_logger;
pub(crate) mod tool;

use env_extract::{ConfigStruct as EnvConfig, EnvVar};

#[derive(Debug, EnvVar)]
#[var_name = "XUL_LOG"]
#[case(convert = "lowercase")]
enum LogLevel {
    Verbose,
    Debug,
    #[default]
    Info,
}

#[derive(Debug, EnvConfig)]
struct Config {
    /// The API key for authentication
    xul_xai_api_key: String,
    /// The debug log level
    #[enumerated]
    xul_log: LogLevel,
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
    toolbox.register_tool(tool::TheAnswerTool::default());
    toolbox.register_tool(tool::SleepTool);

    let mut agent = agent::Agent::new(config.xul_xai_api_key, toolbox).await?;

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
            ever need to stop and wait for further instruction, simply do not invoke a tool in your
            response; the agent will automatically pause and wait for further input.

            The goal is to complete the user's request as best as possible, using the tools
            at your disposal, pausing only when absolutely necessary. Attempt to resolve the problem
            autonomously, even if it takes many steps and tool calls. Good luck, XUL.
        "#
            .into(),
        ),
        agent::Prompt::User(
            r#"
            What is the answer to life, the universe, and everything?
            Try the tool I've given you, and see if the answer makes sense.
            Note that it's a little buggy, so you may need to call it multiple times.
            It seems to change every 5-10 seconds. See if you can catch it at a time
            when it returns the correct answer, then report back what happened.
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
                log::info!(
                    "Agent is calling tool '{name}' as '{id}' with parameters: {parameters}"
                );
            }
            agent::AgentEvent::ToolResponse { id, content } => {
                log::info!("Agent received tool response for call '{id}': {content}");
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
