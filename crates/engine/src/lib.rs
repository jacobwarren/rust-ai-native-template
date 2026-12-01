//! Shared application behavior used by the CLI and the JSON-lines driver.
mod protocol;
pub mod store;
pub use protocol::{Driver, Request, capabilities};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use starter_domain::board::{Board, Title};

pub const MAX_COMMANDS: usize = 256;
pub const MAX_BYTES: usize = 262_144;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Error {
    pub code: &'static str,
    pub message: String,
}

impl Error {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// A strict command wire format; domain admission occurs before any edit.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Add { title: String },
    Complete { id: u64 },
    Remove { id: u64 },
    Undo {},
    ClearDone {},
}

#[derive(Clone, Debug, Default)]
pub struct Session {
    board: Board,
    history: Vec<Board>,
    journal: Vec<Command>,
}

impl Session {
    pub fn execute(&mut self, command: Command) -> Result<Value> {
        if self.journal.len() >= MAX_COMMANDS {
            return Err(Error::new(
                "capacity",
                format!("journal capacity reached ({MAX_COMMANDS} commands)"),
            ));
        }
        // Prepare a candidate, then commit. Errors leave board/history/journal unchanged.
        let mut next = self.board.clone();
        let result = match &command {
            Command::Add { title } => {
                let title =
                    Title::try_from(title.as_str()).map_err(|e| Error::new("invalid_title", e))?;
                let id = next.add(title).map_err(|e| Error::new("capacity", e))?;
                json!({"id":id})
            }
            Command::Complete { id } => {
                next.complete(*id)
                    .map_err(|e| Error::new("invalid_task", e))?;
                json!({"id":id})
            }
            Command::Remove { id } => {
                next.remove(*id)
                    .map_err(|e| Error::new("invalid_task", e))?;
                json!({"id":id})
            }
            Command::ClearDone {} => {
                let removed = next
                    .clear_done()
                    .map_err(|e| Error::new("nothing_to_clear", e))?;
                json!({"removed":removed})
            }
            Command::Undo {} => {
                next = self
                    .history
                    .last()
                    .cloned()
                    .ok_or_else(|| Error::new("no_undo", "nothing to undo"))?;
                json!({"undone":true})
            }
        };
        if matches!(command, Command::Undo {}) {
            self.history.pop();
        } else {
            self.history.push(self.board.clone());
        }
        self.board = next;
        self.journal.push(command);
        Ok(result)
    }

    pub fn inspect(&self) -> Value {
        let tasks: Vec<_> = self
            .board
            .tasks()
            .iter()
            .map(|(id, task)| json!({"id":id,"title":task.title.as_str(),"done":task.done}))
            .collect();
        json!({"tasks":tasks,"next_id":self.board.next_id(),"revision":self.journal.len(),"can_undo":!self.history.is_empty()})
    }

    /// True when at least one task is completed, so `clear_done` can succeed.
    pub fn has_done(&self) -> bool {
        self.board.tasks().values().any(|task| task.done)
    }

    /// Read-only counts for the live board; never touches history or journal.
    pub fn stats(&self) -> Value {
        let tasks = self.board.tasks();
        let done = tasks.values().filter(|task| task.done).count();
        json!({"total":tasks.len(),"open":tasks.len() - done,"done":done})
    }

    pub fn journal(&self) -> &[Command] {
        &self.journal
    }

    /// Fresh-state replay is all-or-nothing; it does not append to the current session.
    pub fn replay(&mut self, commands: Vec<Command>) -> Result<()> {
        if commands.len() > MAX_COMMANDS {
            return Err(Error::new(
                "capacity",
                format!("replay exceeds {MAX_COMMANDS} commands"),
            ));
        }
        let mut candidate = Self::default();
        for (index, command) in commands.into_iter().enumerate() {
            candidate
                .execute(command)
                .map_err(|e| Error::new("replay_failed", format!("step {index}: {}", e.message)))?;
        }
        *self = candidate;
        Ok(())
    }
}
