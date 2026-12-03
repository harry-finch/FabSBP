//! Append-only crash-tolerant NDJSON execution journal (`M6` / `R-007`).

use crate::{JobIdentity, JournalError, JournalRecordKind};
use fabsbp_core::{EventId, MachineState, ProgramState};
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_JOURNAL_SEQ: AtomicU64 = AtomicU64::new(1);

/// Returns the default persistent directory for FabSBP durable execution journals (`AUD-010`).
///
/// Honors `FABSBP_JOURNAL_DIR` when set, otherwise uses `$HOME/.local/state/fabsbp/journals`
/// (never `/tmp` unless `$HOME` is unavailable).
#[must_use]
pub fn default_journal_dir() -> PathBuf {
    if let Ok(explicit) = std::env::var("FABSBP_JOURNAL_DIR") {
        if !explicit.trim().is_empty() {
            return PathBuf::from(explicit);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home)
                .join(".local")
                .join("state")
                .join("fabsbp")
                .join("journals");
        }
    }
    std::env::temp_dir().join("fabsbp-journals")
}

/// Allocates a collision-resistant, per-run journal file path under `dir`.
#[must_use]
pub fn allocate_unique_journal_path(dir: impl AsRef<Path>, prefix: &str) -> PathBuf {
    let epoch_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    let seq = NEXT_JOURNAL_SEQ.fetch_add(1, Ordering::Relaxed);
    dir.as_ref().join(format!(
        "{prefix}-{epoch_ms}-{}-{seq}.ndjson",
        std::process::id()
    ))
}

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
    /// `true` when `ControllerLost` was recorded in the journal (`AUD-105`).
    pub controller_lost: bool,
    /// `true` when `Aborted` was recorded in the journal (`AUD-105`).
    pub aborted: bool,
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
    ///
    /// Note: prefer [`Self::create_exclusive`] for production jobs so previous crash journals
    /// can never be truncated.
    pub fn create(
        path: impl AsRef<Path>,
        identity: &JobIdentity,
        timestamp_ms: u64,
    ) -> Result<Self, JournalError> {
        Self::open_new(path, identity, timestamp_ms, false)
    }

    /// Creates a new durable journal file exclusively (`O_CREAT | O_EXCL`), refusing to
    /// overwrite or truncate any existing journal file (`AUD-010`).
    pub fn create_exclusive(
        path: impl AsRef<Path>,
        identity: &JobIdentity,
        timestamp_ms: u64,
    ) -> Result<Self, JournalError> {
        Self::open_new(path, identity, timestamp_ms, true)
    }

    fn open_new(
        path: impl AsRef<Path>,
        identity: &JobIdentity,
        timestamp_ms: u64,
        exclusive: bool,
    ) -> Result<Self, JournalError> {
        let path_buf = path.as_ref().to_path_buf();
        if let Some(parent) = path_buf.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| JournalError::Io(e.to_string()))?;
            }
        }
        let mut opts = OpenOptions::new();
        opts.write(true);
        if exclusive {
            opts.create_new(true);
        } else {
            opts.create(true).truncate(true);
        }
        let file = opts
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
#[allow(clippy::too_many_lines)]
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
    let mut controller_lost = false;
    let mut aborted = false;
    let mut expected_seq = 1_u64;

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

        if entry.seq != expected_seq {
            return Err(JournalError::SequenceDiscontinuity {
                expected: expected_seq,
                found: entry.seq,
                line: idx + 1,
            });
        }
        expected_seq += 1;

        match &entry.kind {
            JournalRecordKind::JobLoaded(id) => {
                if identity.is_some() {
                    return Err(JournalError::DuplicateJobIdentity { line: idx + 1 });
                }
                identity = Some(id.clone());
            }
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
                last_checkpoint = Some((**cp).clone());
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
            JournalRecordKind::Aborted => {
                aborted = true;
                paused_cleanly = false;
            }
            JournalRecordKind::ControllerLost => {
                controller_lost = true;
                paused_cleanly = false;
            }
            JournalRecordKind::PauseRequested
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
        controller_lost,
        aborted,
    })
}
