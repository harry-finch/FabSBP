//! Append-only crash-tolerant NDJSON execution journal (`M6` / `R-007`).

use crate::{JobIdentity, JournalError, JournalRecordKind};
use fabsbp_core::{EventId, MachineState, ProgramState};
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

/// Durable checkpoint capturing confirmed hardware & logical state at a known point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExecutionCheckpoint {
    pub checkpoint_id: String,
    pub last_buffered_event: Option<EventId>,
    pub last_confirmed_event: Option<EventId>,
    pub hardware_steps_xyz: Option<[i32; 3]>,
    pub program_state: ProgramState,
    pub machine_state: MachineState,
    pub feed_override_pct: u16,
    pub elapsed_ms: u64,
}

/// Single sequenced line appended to the durable NDJSON execution journal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub kind: JournalRecordKind,
}

/// Summary produced when loading a journal after a clean stop or crash.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq)]
pub struct JournalReplaySummary {
    pub identity: JobIdentity,
    pub entries: Vec<JournalEntry>,
    pub last_buffered_event: Option<EventId>,
    pub last_confirmed_event: Option<EventId>,
    pub last_checkpoint: Option<ExecutionCheckpoint>,
    pub truncated_trailing_line: bool,
    pub completed: bool,
    pub paused_cleanly: bool,
    pub jogged_during_pause: bool,
}

/// Append-only NDJSON journal writer on disk (never blocks motion streaming with heavy DB locks).
#[derive(Debug)]
pub struct AppendJournal {
    path: PathBuf,
    file: File,
    next_seq: u64,
}

impl AppendJournal {
    /// Creates a new durable journal file with its immutable `JobIdentity` header record.
    pub fn create(
        path: impl AsRef<Path>,
        identity: &JobIdentity,
        timestamp_ms: u64,
    ) -> Result<Self, JournalError> {
        let path_buf = path.as_ref().to_path_buf();
        if let Some(parent) = path_buf.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| JournalError::Io(e.to_string()))?;
            }
        }
        let file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&path_buf)
            .map_err(|e| JournalError::Io(e.to_string()))?;

        let mut journal = Self {
            path: path_buf,
            file,
            next_seq: 1,
        };
        journal.append(
            timestamp_ms,
            JournalRecordKind::JobLoaded(identity.clone()),
            true,
        )?;
        Ok(journal)
    }

    /// Appends a single sequenced record; `sync_data` forces durability on checkpoints/transitions.
    pub fn append(
        &mut self,
        timestamp_ms: u64,
        kind: JournalRecordKind,
        sync_data: bool,
    ) -> Result<JournalEntry, JournalError> {
        let entry = JournalEntry {
            seq: self.next_seq,
            timestamp_ms,
            kind,
        };
        let line = serde_json::to_string(&entry).map_err(|e| JournalError::Serde(e.to_string()))?;
        writeln!(self.file, "{line}").map_err(|e| JournalError::Io(e.to_string()))?;
        self.file
            .flush()
            .map_err(|e| JournalError::Io(e.to_string()))?;
        if sync_data {
            self.file
                .sync_data()
                .map_err(|e| JournalError::Io(e.to_string()))?;
        }
        self.next_seq += 1;
        Ok(entry)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Replays a journal file from disk, tolerating a single truncated trailing line from a crash.
pub fn load_journal(path: impl AsRef<Path>) -> Result<JournalReplaySummary, JournalError> {
    let file = File::open(path.as_ref()).map_err(|e| JournalError::Io(e.to_string()))?;
    let reader = BufReader::new(file);
    let lines: Vec<String> = reader
        .lines()
        .collect::<Result<_, _>>()
        .map_err(|e| JournalError::Io(e.to_string()))?;

    let mut identity: Option<JobIdentity> = None;
    let mut entries = Vec::new();
    let mut last_buffered_event = None;
    let mut last_confirmed_event = None;
    let mut last_checkpoint = None;
    let mut truncated_trailing_line = false;
    let mut completed = false;
    let mut paused_cleanly = false;
    let mut jogged_during_pause = false;

    for (idx, raw_line) in lines.iter().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let is_last = idx + 1 == lines.len();
        let entry: JournalEntry = match serde_json::from_str(trimmed) {
            Ok(parsed) => parsed,
            Err(_) if is_last => {
                truncated_trailing_line = true;
                break;
            }
            Err(err) => {
                return Err(JournalError::CorruptJournal {
                    line: idx + 1,
                    detail: err.to_string(),
                });
            }
        };

        match &entry.kind {
            JournalRecordKind::JobLoaded(id) => identity = Some(id.clone()),
            JournalRecordKind::EventBuffered(id) => {
                last_buffered_event = Some(*id);
                paused_cleanly = false;
            }
            JournalRecordKind::EventConfirmed(id) => {
                last_confirmed_event = Some(*id);
            }
            JournalRecordKind::Checkpoint(cp) => {
                if let Some(ev) = cp.last_buffered_event {
                    last_buffered_event = Some(ev);
                }
                if let Some(ev) = cp.last_confirmed_event {
                    last_confirmed_event = Some(ev);
                }
                last_checkpoint = Some(cp.clone());
            }
            JournalRecordKind::PauseConfirmed => {
                paused_cleanly = true;
                jogged_during_pause = false;
            }
            JournalRecordKind::ManualInterventionDuringPause => {
                jogged_during_pause = true;
            }
            JournalRecordKind::Resumed => {
                paused_cleanly = false;
                jogged_during_pause = false;
            }
            JournalRecordKind::JobCompleted => {
                completed = true;
                paused_cleanly = false;
            }
            JournalRecordKind::PauseRequested
            | JournalRecordKind::Aborted
            | JournalRecordKind::ControllerLost
            | JournalRecordKind::FeedOverrideChanged(_)
            | JournalRecordKind::WorkflowStepExecuted { .. }
            | JournalRecordKind::ToolChangeInvalidatedZ { .. } => {}
        }
        entries.push(entry);
    }

    let identity = identity.ok_or(JournalError::MissingJobIdentity)?;
    Ok(JournalReplaySummary {
        identity,
        entries,
        last_buffered_event,
        last_confirmed_event,
        last_checkpoint,
        truncated_trailing_line,
        completed,
        paused_cleanly,
        jogged_during_pause,
    })
}
