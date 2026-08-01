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
    let _ = tasks.observe_workload("inspect-task-1", 8, 2);
    let _ = tasks.record_result_batch("inspect-task-1");

    let running = tasks.get("inspect-task-1").unwrap();
    assert_eq!(running.status, TaskStatus::Running);
    assert_eq!(running.processed, 3);
    assert_eq!(running.total, 10);
    assert_eq!(running.performance.progress_events, 1);
    assert_eq!(running.performance.result_batches, 1);
    assert_eq!(running.performance.peak_active, 8);
    assert_eq!(running.performance.peak_queued, 7);
    assert!(running
        .performance
        .phase_durations_ms
        .contains_key("starting"));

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

#[test]
fn task_manager_restores_completed_summaries_after_restart() {
    let root = std::env::temp_dir().join(format!(
        "sub2api-forge-task-repository-{}-{}",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    let repository = root.join("tasks.json");
    fs::create_dir_all(&root).unwrap();

    {
        let tasks = TaskManager::persistent(repository.clone()).unwrap();
        let task = tasks
            .begin("persisted-convert-1".into(), TaskKind::Convert)
            .unwrap();
        task.finish_with_summary(Ok::<_, anyhow::Error>(7usize), None, |accounts| {
            TaskOutcome::new(json!({ "accounts": accounts }))
        })
        .unwrap();
    }

    let restored = TaskManager::persistent(repository).unwrap();
    let snapshot = restored.get("persisted-convert-1").unwrap();
    assert_eq!(snapshot.status, TaskStatus::Completed);
    assert_eq!(snapshot.outcome.unwrap().summary["accounts"], 7);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn task_manager_marks_unfinished_tasks_as_interrupted_after_restart() {
    let root = std::env::temp_dir().join(format!(
        "sub2api-forge-interrupted-task-{}-{}",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    let repository = root.join("tasks.json");
    fs::create_dir_all(&root).unwrap();

    {
        let tasks = TaskManager::persistent(repository.clone()).unwrap();
        let _unfinished = tasks
            .begin("interrupted-inspect-1".into(), TaskKind::Inspect)
            .unwrap();
    }

    let restored = TaskManager::persistent(repository).unwrap();
    let snapshot = restored.get("interrupted-inspect-1").unwrap();
    assert_eq!(snapshot.status, TaskStatus::Failed);
    assert_eq!(snapshot.phase, "interrupted");
    assert!(snapshot.message.contains("任务已中断"));
    assert!(snapshot.outcome.is_none());
    let _ = fs::remove_dir_all(root);
}
