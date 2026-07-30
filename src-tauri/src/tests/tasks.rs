use super::*;

#[test]
fn task_manager_tracks_progress_and_cancellation() {
    let tasks = TaskManager::default();
    let task = tasks
        .begin("inspect-task-1".into(), TaskKind::Inspect)
        .unwrap();
    let cancellation = task.cancellation();
    let _ = tasks.update_progress(&TaskProgressEvent {
        task_id: "inspect-task-1".into(),
        phase: "inspecting".into(),
        processed: 3,
        total: 10,
        counts: BTreeMap::from([("available".into(), 2)]),
        message: "已完成 3/10".into(),
        performance: None,
    });

    let running = tasks.get("inspect-task-1").unwrap();
    assert_eq!(running.status, TaskStatus::Running);
    assert_eq!(running.processed, 3);
    assert_eq!(running.total, 10);

    let cancelling = tasks.cancel("inspect-task-1").unwrap();
    assert_eq!(cancelling.status, TaskStatus::Cancelling);
    assert!(cancellation.is_cancelled());

    let result: CommandResult<()> = task.finish(Err(anyhow::anyhow!("任务已取消")));
    let error = result.unwrap_err();
    assert_eq!(error.category, ErrorCategory::Cancelled);
    assert_eq!(
        tasks.get("inspect-task-1").unwrap().status,
        TaskStatus::Cancelled
    );
}
#[test]
fn task_manager_rejects_duplicate_and_invalid_ids() {
    let tasks = TaskManager::default();
    let _task = tasks
        .begin("convert-task-1".into(), TaskKind::Convert)
        .unwrap();
    let duplicate = tasks
        .begin("convert-task-1".into(), TaskKind::Convert)
        .err()
        .unwrap();
    assert_eq!(duplicate.code, "task_id_conflict");

    let invalid = tasks
        .begin("invalid task id".into(), TaskKind::Split)
        .err()
        .unwrap();
    assert_eq!(invalid.code, "invalid_task_id");
    assert_eq!(invalid.category, ErrorCategory::Validation);
}

#[test]
fn task_manager_retains_safe_completion_outcome() {
    let tasks = TaskManager::default();
    let task = tasks
        .begin("convert-outcome-1".into(), TaskKind::Convert)
        .unwrap();

    let value = task
        .finish_with_summary(Ok::<_, anyhow::Error>(42usize), None, |accounts| {
            TaskOutcome::new(json!({ "accounts": accounts }))
                .with_result_ref(Some("C:/exports/sub2api.json".into()))
        })
        .unwrap();

    assert_eq!(value, 42);
    let snapshot = tasks.get("convert-outcome-1").unwrap();
    assert_eq!(snapshot.status, TaskStatus::Completed);
    let outcome = snapshot.outcome.expect("completed task outcome");
    assert_eq!(outcome.summary["accounts"], 42);
    assert_eq!(
        outcome.result_ref.as_deref(),
        Some("C:/exports/sub2api.json")
    );
}
