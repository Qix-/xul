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
    /// The prompt file to read/write prompts to/from
    xul_prompt_file: String,
}

async fn wait_for_prompt(prompt_file: &str) -> Result<String, Box<dyn std::error::Error>> {
    log::info!("waiting for new prompt from the prompt file");
    loop {
        let content = tokio::fs::read_to_string(prompt_file).await?;
        let lines: Vec<&str> = content.trim().lines().collect();
        if let Some(&last_line) = lines.last()
            && last_line == "EXECUTE"
        {
            println!("Detected EXECUTE command in prompt file.");
            let len = lines.len();
            if len >= 2 {
                let mut i = len - 2;
                loop {
                    println!("   checking line {}: {}", i, lines[i]);
                    if lines[i] == "PROMPT" {
                        let start = i + 1;
                        let end = len - 1;
                        println!(
                            "   found PROMPT at line {}, extracting lines {} to {}",
                            i, start, end
                        );
                        if start < end {
                            println!("   returning prompt:\n{}", lines[start..end].join("\n"));
                            return Ok(lines[start..end].join("\n"));
                        }
                    }

                    if i == 0 {
                        break;
                    }

                    i -= 1;
                }
            }
        }
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::get();

    print!("Enter XAI API key: ");
    io::stdout().flush()?;

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let api_key = input.trim().to_string();

    let prompt_file = &config.xul_prompt_file;
    if prompt_file.is_empty() {
        return Err("XUL_PROMPT_FILE environment variable is required".into());
    }

    let verbosity = match config.xul_log {
        LogLevel::Verbose => log::LevelFilter::Trace,
        LogLevel::Debug => log::LevelFilter::Debug,
        LogLevel::Info => log::LevelFilter::Info,
    };

    log::set_max_level(verbosity);

    human_logger::init_file(Some(prompt_file))?;

    log::info!("starting Grok Unleashed client");

    let mut toolbox = tool::ToolBox::default();
    toolbox.register_tool(tool::SleepTool);
    toolbox.register_tool(tool::ListDirectoryTool);
    toolbox.register_tool(tool::ReadFileTool);
    toolbox.register_tool(tool::WriteFileTool);
    toolbox.register_tool(tool::ShellTool);

    let mut agent =
        agent::Agent::new(api_key, toolbox, config.xul_unleashed == Unleashed::Yes).await?;

    let system_prompt = r#"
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
    .to_string();

    #[allow(unreachable_code)]
    let mut first_run = true;
    loop {
        let user_prompt = wait_for_prompt(prompt_file).await?;
        let prompts = if first_run {
            first_run = false;
            vec![
                agent::Prompt::System(system_prompt.clone()),
                agent::Prompt::User(user_prompt.clone()),
            ]
        } else {
            vec![agent::Prompt::User(user_prompt.clone())]
        };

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
    }
}
