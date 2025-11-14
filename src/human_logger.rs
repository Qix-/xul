use std::{fmt, io::Write};

use colored::Colorize;
use log::{Metadata, Record};

static HUMAN_LOGGER: HumanLogger = HumanLogger;

struct HumanLogger;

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
                write!(f, " ")?;
            }
            write!(f, "{}{}{}", k.bold(), "=".dimmed(), v.yellow())?;
        }

        "]".dimmed().fmt(f)?;

        Ok(())
    }
}

pub fn init() {
    log::set_logger(&HUMAN_LOGGER).unwrap();
}
