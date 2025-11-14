use std::error::Error;
use tokio::fs;
use tokio::io::AsyncWriteExt;
use tokio::time;

pub async fn wait_for_prompt(prompt_file: &str) -> Result<String, Box<dyn Error>> {
    log::info!("waiting for new prompt from the prompt file");
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(prompt_file)
        .await?;
    file.write_all(b"\n\nPROMPT\n").await?;
    file.sync_all().await?;

    loop {
        let content = fs::read_to_string(prompt_file).await?;
        let lines: Vec<&str> = content.trim().lines().collect();
        if let Some(&last_line) = lines.last()
            && last_line == "EXECUTE"
        {
            let mut file = fs::OpenOptions::new()
                .append(true)
                .open(prompt_file)
                .await?;
            let len = lines.len();
            if len >= 2 {
                let mut i = len - 2;
                loop {
                    if lines[i] == "PROMPT" {
                        let start = i + 1;
                        let end = len - 1;
                        if start < end {
                            file.write_all(b"\n\n").await?;
                            file.sync_all().await?;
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
        time::sleep(time::Duration::from_millis(100)).await;
    }
}
