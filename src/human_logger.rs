use std::fs::OpenOptions;
use std::{fmt, io::Write};

use colored::Colorize;
use log::{Level, Metadata, Record};

#[derive(Debug)]
struct HumanLogger;

static HUMAN_LOGGER: HumanLogger = HumanLogger;

impl log::Log for HumanLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &Record) {
        if self.enabled(record.metadata()) {
            let tag = match record.level() {
                log::Level::Error => "[E]".bright_red().bold(),
                log::Level::Warn => "[W]".bright_yellow().bold(),
                log::Level::Info => "[I]".bright_green().bold(),
                log::Level::Debug => "[D]".blue(),
                log::Level::Trace => "[T]".bright_black(),
            };

            let mut kvvisitor = KvVisitor::default();
            record.key_values().visit(&mut kvvisitor).ok();

            println!(
                "{tag} {} {} {kvvisitor}",
                record.target().dimmed(),
                record.args()
            );
        }
    }

    fn flush(&self) {
        // best-effort
        std::io::stdout().flush().ok();
    }
}

#[derive(Default)]
struct KvVisitor {
    kvs: Vec<(String, String)>,
}

impl log::kv::VisitSource<'_> for KvVisitor {
    fn visit_pair(
        &mut self,
        key: log::kv::Key,
        value: log::kv::Value<'_>,
    ) -> Result<(), log::kv::Error> {
        self.kvs.push((key.to_string(), value.to_string()));
        Ok(())
    }
}

impl fmt::Display for KvVisitor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.kvs.is_empty() {
            return Ok(());
        }

        "[".dimmed().fmt(f)?;

        for (i, (k, v)) in self.kvs.iter().enumerate() {
            if i > 0 {
                " ".fmt(f)?;
            }
            write!(f, "{}{}{}", k.bold(), "=".dimmed(), v.yellow())?;
        }

        "]".dimmed().fmt(f)?;

        Ok(())
    }
}

#[derive(Debug)]
struct FileLogger {
    path: String,
}

impl FileLogger {
    fn new(path: &str) -> Self {
        Self {
            path: path.to_string(),
        }
    }
}

impl log::Log for FileLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        let level = metadata.level();
        level <= Level::Info
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }

        let tag = match record.level() {
            log::Level::Error => "[E]".to_string(),
            log::Level::Warn => "[W]".to_string(),
            log::Level::Info => "[I]".to_string(),
            log::Level::Debug => "[D]".to_string(),
            log::Level::Trace => "[T]".to_string(),
        };

        let mut kv_visitor = KvVisitor::default();
        record.key_values().visit(&mut kv_visitor).ok();

        let kv_str = if kv_visitor.kvs.is_empty() {
            String::new()
        } else {
            let mut s = String::from("[");
            for (i, (k, v)) in kv_visitor.kvs.iter().enumerate() {
                if i > 0 {
                    s.push(' ');
                }
                s.push_str(k);
                s.push('=');
                s.push_str(v);
            }
            s.push(']');
            s
        };

        let line = format!("{} {} {} {}", tag, record.target(), record.args(), kv_str);
        let trimmed = line.trim_end_matches(' ');

        if let Ok(mut file) = OpenOptions::new()
            .append(true)
            .create(true)
            .open(&self.path)
        {
            let _ = writeln!(file, "{}", trimmed);
            let _ = file.flush();
        }
    }

    fn flush(&self) {
        // best effort, open and flush, but since no open file, ignore
    }
}

#[derive(Debug)]
struct MultiLogger {
    human: &'static HumanLogger,
    file: Option<&'static FileLogger>,
}

impl log::Log for MultiLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        self.human.enabled(metadata) || self.file.as_ref().is_some_and(|f| f.enabled(metadata))
    }

    fn log(&self, record: &Record) {
        self.human.log(record);
        if let Some(f) = self.file.as_ref() {
            f.log(record);
        }
    }

    fn flush(&self) {
        self.human.flush();
        if let Some(f) = self.file.as_ref() {
            f.flush();
        }
    }
}

pub fn init() {
    log::set_logger(&HUMAN_LOGGER).expect("Failed to set human logger");
}

pub fn init_file(path: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(p) = path {
        let file_logger = Box::new(FileLogger::new(p));
        let file_logger: &'static FileLogger = Box::leak(file_logger);
        let multi = Box::new(MultiLogger {
            human: &HUMAN_LOGGER,
            file: Some(file_logger),
        });
        let multi: &'static MultiLogger = Box::leak(multi);
        log::set_logger(multi).expect("Failed to set multi logger");
    } else {
        init();
    }
    Ok(())
}
