use crate::{
    CommandError, CommandResult, DomainError, TaskCancellation, TaskKind, TaskManager, TaskOutcome,
};
use anyhow::Result;
use std::future::Future;
use tauri::AppHandle;

pub(crate) async fn run_managed_async<T, Operation, OperationFuture, Summarize>(
    app: &AppHandle,
    tasks: &TaskManager,
    task_id: String,
    kind: TaskKind,
    operation: Operation,
    summarize: Summarize,
) -> CommandResult<T>
where
    Operation: FnOnce(TaskCancellation) -> OperationFuture,
    OperationFuture: Future<Output = Result<T>>,
    Summarize: FnOnce(&T) -> TaskOutcome,
{
    let task = tasks.begin(task_id, kind)?;
    let result = operation(task.cancellation()).await;
    task.finish_with_summary(result, Some(app), summarize)
}

pub(crate) async fn run_managed_blocking<T, Operation, Summarize>(
    app: &AppHandle,
    tasks: &TaskManager,
    task_id: String,
    kind: TaskKind,
    label: &'static str,
    operation: Operation,
    summarize: Summarize,
) -> CommandResult<T>
where
    T: Send + 'static,
    Operation: FnOnce(AppHandle, TaskCancellation) -> Result<T> + Send + 'static,
    Summarize: FnOnce(&T) -> TaskOutcome,
{
    let task = tasks.begin(task_id, kind)?;
    let task_app = app.clone();
    let cancellation = task.cancellation();
    let result = run_blocking_operation(label, move || operation(task_app, cancellation)).await;
    task.finish_with_summary(result, Some(app), summarize)
}

pub(crate) async fn run_blocking_command<T, Operation>(
    label: &'static str,
    operation: Operation,
) -> CommandResult<T>
where
    T: Send + 'static,
    Operation: FnOnce() -> Result<T> + Send + 'static,
{
    run_blocking_operation(label, operation)
        .await
        .map_err(CommandError::from)
}

async fn run_blocking_operation<T, Operation>(
    label: &'static str,
    operation: Operation,
) -> Result<T>
where
    T: Send + 'static,
    Operation: FnOnce() -> Result<T> + Send + 'static,
{
    tokio::task::spawn_blocking(operation)
        .await
        .map_err(|error| {
            anyhow::Error::new(
                DomainError::task("task_join_failed", format!("{label}任务执行失败: {error}"))
                    .with_source(error),
            )
        })?
}
