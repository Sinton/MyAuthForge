use crate::{CommandError, CommandResult, DomainError, TaskProgressEvent};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{AppHandle, Emitter};
use tokio::sync::Notify;

const MAX_RETAINED_TASKS: usize = 100;
pub(crate) const TASK_UPDATED_EVENT: &str = "task-updated";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskKind {
    AuthRegistry,
    Inspect,
    Reverse,
    Convert,
    Split,
    Preflight,
    Preview,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Running,
    Cancelling,
    Completed,
    Failed,
    Cancelled,
}

impl TaskStatus {
    fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskSnapshot {
    pub task_id: String,
    pub kind: TaskKind,
    pub status: TaskStatus,
    pub phase: String,
    pub processed: usize,
    pub total: usize,
    pub counts: BTreeMap<String, usize>,
    pub message: String,
    pub started_at: String,
    pub updated_at: String,
    pub outcome: Option<TaskOutcome>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskOutcome {
    pub summary: Value,
    pub result_ref: Option<String>,
}

impl TaskOutcome {
    pub(crate) fn new(summary: Value) -> Self {
        Self {
            summary,
            result_ref: None,
        }
    }

    pub(crate) fn with_result_ref(mut self, result_ref: Option<String>) -> Self {
        self.result_ref = result_ref.filter(|value| !value.trim().is_empty());
        self
    }
}

#[derive(Clone, Default)]
pub struct TaskCancellation {
    cancelled: Arc<AtomicBool>,
    notify: Arc<Notify>,
}

impl TaskCancellation {
    pub(crate) fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        self.notify.notify_waiters();
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    pub(crate) async fn cancelled(&self) {
        loop {
            if self.is_cancelled() {
                return;
            }
            let notified = self.notify.notified();
            if self.is_cancelled() {
                return;
            }
            notified.await;
        }
    }
}

#[derive(Clone, Default)]
pub struct TaskManager {
    inner: Arc<Mutex<TaskStore>>,
}

#[derive(Default)]
struct TaskStore {
    tasks: HashMap<String, TaskEntry>,
    order: Vec<String>,
}

struct TaskEntry {
    snapshot: TaskSnapshot,
    cancellation: TaskCancellation,
}

#[derive(Clone)]
pub(crate) struct ManagedTask {
    task_id: String,
    manager: TaskManager,
    cancellation: TaskCancellation,
}

impl TaskManager {
    pub(crate) fn begin(&self, task_id: String, kind: TaskKind) -> CommandResult<ManagedTask> {
        validate_task_id(&task_id)?;
        let mut store = self.store();
        if store.tasks.contains_key(&task_id) {
            return Err(CommandError::conflict(
                "task_id_conflict",
                format!("任务 ID 已存在: {task_id}"),
            ));
        }
        trim_terminal_tasks(&mut store);
        if store.tasks.len() >= MAX_RETAINED_TASKS {
            return Err(CommandError::conflict(
                "task_capacity_reached",
                format!("后台任务数量已达到上限 {MAX_RETAINED_TASKS}，请等待当前任务结束"),
            ));
        }
        let now = Utc::now().to_rfc3339();
        let cancellation = TaskCancellation::default();
        store.order.push(task_id.clone());
        store.tasks.insert(
            task_id.clone(),
            TaskEntry {
                snapshot: TaskSnapshot {
                    task_id: task_id.clone(),
                    kind,
                    status: TaskStatus::Running,
                    phase: "starting".into(),
                    processed: 0,
                    total: 0,
                    counts: BTreeMap::new(),
                    message: "任务已创建".into(),
                    started_at: now.clone(),
                    updated_at: now,
                    outcome: None,
                },
                cancellation: cancellation.clone(),
            },
        );
        Ok(ManagedTask {
            task_id,
            manager: self.clone(),
            cancellation,
        })
    }

    pub(crate) fn update_progress(&self, progress: &TaskProgressEvent) -> Option<TaskSnapshot> {
        let mut store = self.store();
        let entry = store.tasks.get_mut(&progress.task_id)?;
        if entry.snapshot.status.is_terminal() {
            return Some(entry.snapshot.clone());
        }
        entry.snapshot.phase = progress.phase.clone();
        entry.snapshot.processed = progress.processed;
        entry.snapshot.total = progress.total;
        entry.snapshot.counts = progress.counts.clone();
        entry.snapshot.message = progress.message.clone();
        entry.snapshot.updated_at = Utc::now().to_rfc3339();
        Some(entry.snapshot.clone())
    }

    pub(crate) fn get(&self, task_id: &str) -> CommandResult<TaskSnapshot> {
        self.store()
            .tasks
            .get(task_id)
            .map(|entry| entry.snapshot.clone())
            .ok_or_else(|| {
                CommandError::not_found("task_not_found", format!("未找到任务: {task_id}"))
            })
    }

    pub(crate) fn list(&self) -> Vec<TaskSnapshot> {
        let store = self.store();
        store
            .order
            .iter()
            .rev()
            .filter_map(|task_id| store.tasks.get(task_id))
            .map(|entry| entry.snapshot.clone())
            .collect()
    }

    pub(crate) fn cancel(&self, task_id: &str) -> CommandResult<TaskSnapshot> {
        let mut store = self.store();
        let entry = store.tasks.get_mut(task_id).ok_or_else(|| {
            CommandError::not_found("task_not_found", format!("未找到任务: {task_id}"))
        })?;
        if !entry.snapshot.status.is_terminal() {
            entry.cancellation.cancel();
            entry.snapshot.status = TaskStatus::Cancelling;
            entry.snapshot.phase = "cancelling".into();
            entry.snapshot.message = "正在取消任务".into();
            entry.snapshot.updated_at = Utc::now().to_rfc3339();
        }
        Ok(entry.snapshot.clone())
    }

    fn finish(
        &self,
        task_id: &str,
        status: TaskStatus,
        message: String,
        outcome: Option<TaskOutcome>,
    ) {
        let mut store = self.store();
        let Some(entry) = store.tasks.get_mut(task_id) else {
            return;
        };
        entry.snapshot.status = status;
        entry.snapshot.phase = match status {
            TaskStatus::Completed => "completed",
            TaskStatus::Cancelled => "cancelled",
            TaskStatus::Failed => "failed",
            TaskStatus::Running => "running",
            TaskStatus::Cancelling => "cancelling",
        }
        .into();
        entry.snapshot.message = message;
        entry.snapshot.updated_at = Utc::now().to_rfc3339();
        entry.snapshot.outcome = outcome;
    }

    fn store(&self) -> MutexGuard<'_, TaskStore> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl ManagedTask {
    pub(crate) fn cancellation(&self) -> TaskCancellation {
        self.cancellation.clone()
    }

    #[cfg(test)]
    pub(crate) fn finish<T>(self, result: anyhow::Result<T>) -> CommandResult<T> {
        self.finish_with_outcome(result, None, |_| None)
    }

    pub(crate) fn finish_with_summary<T, F>(
        self,
        result: anyhow::Result<T>,
        app: Option<&AppHandle>,
        summarize: F,
    ) -> CommandResult<T>
    where
        F: FnOnce(&T) -> TaskOutcome,
    {
        self.finish_with_outcome(result, app, |value| Some(summarize(value)))
    }

    fn finish_with_outcome<T, F>(
        self,
        result: anyhow::Result<T>,
        app: Option<&AppHandle>,
        summarize: F,
    ) -> CommandResult<T>
    where
        F: FnOnce(&T) -> Option<TaskOutcome>,
    {
        match result {
            Ok(value) => {
                let outcome = summarize(&value);
                self.manager.finish(
                    &self.task_id,
                    TaskStatus::Completed,
                    "任务已完成".into(),
                    outcome,
                );
                self.emit_snapshot(app);
                Ok(value)
            }
            Err(error) => {
                let cancelled = self.cancellation.is_cancelled();
                self.manager.finish(
                    &self.task_id,
                    if cancelled {
                        TaskStatus::Cancelled
                    } else {
                        TaskStatus::Failed
                    },
                    if cancelled {
                        "任务已取消".into()
                    } else {
                        error.to_string()
                    },
                    None,
                );
                self.emit_snapshot(app);
                Err(if cancelled {
                    CommandError::cancelled()
                } else {
                    CommandError::from(error)
                })
            }
        }
    }

    fn emit_snapshot(&self, app: Option<&AppHandle>) {
        let Some(app) = app else {
            return;
        };
        if let Ok(snapshot) = self.manager.get(&self.task_id) {
            let _ = app.emit(TASK_UPDATED_EVENT, snapshot);
        }
    }
}

pub(crate) fn ensure_task_active(cancellation: Option<&TaskCancellation>) -> anyhow::Result<()> {
    if cancellation.is_some_and(TaskCancellation::is_cancelled) {
        return Err(DomainError::cancelled().into());
    }
    Ok(())
}

fn validate_task_id(task_id: &str) -> CommandResult<()> {
    let valid = !task_id.is_empty()
        && task_id.len() <= 128
        && task_id
            .chars()
            .all(|value| value.is_ascii_alphanumeric() || matches!(value, '-' | '_' | '.'));
    if valid {
        Ok(())
    } else {
        Err(CommandError::validation(
            "invalid_task_id",
            "任务 ID 只能包含字母、数字、点、下划线和短横线，且长度不能超过 128".into(),
        ))
    }
}

fn trim_terminal_tasks(store: &mut TaskStore) {
    while store.tasks.len() >= MAX_RETAINED_TASKS {
        let Some(index) = store.order.iter().position(|task_id| {
            store
                .tasks
                .get(task_id)
                .is_some_and(|entry| entry.snapshot.status.is_terminal())
        }) else {
            break;
        };
        let task_id = store.order.remove(index);
        store.tasks.remove(&task_id);
    }
}
