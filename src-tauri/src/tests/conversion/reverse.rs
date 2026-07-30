use super::*;

#[test]
fn output_conflicts_detect_reverse_export_batch_duplicates() {
    let root = std::env::temp_dir().join(format!(
        "sub2api-reverse-batch-conflict-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let input = json!({
        "accounts": [
            {"name": "same@example.com", "credentials": {"email": "same@example.com"}},
            {"name": "same@example.com", "credentials": {"email": "same@example.com"}},
            {"credentials": {"access_token": "missing-email"}}
        ]
    })
    .to_string();

    let conflict_summary = inner_check_output_conflicts(&OutputConflictRequest {
        task_id: None,
        task: "sub2api_to_cpa".into(),
        convert: None,
        reverse: Some(ReverseRequest {
            input_path: None,
            json_content: Some(input),
            output_dir: Some(root.display().to_string()),
            batch_size: None,
            task_id: None,
            prepared_task_id: None,
            overwrite_existing: None,
            source: None,
            output: None,
        }),
        split: None,
        operation: None,
    })
    .unwrap();

    assert_eq!(conflict_summary.checked_paths, 2);
    assert_eq!(conflict_summary.accounts, Some(3));
    assert_eq!(conflict_summary.estimated_parts, None);
    assert_eq!(conflict_summary.source_files, Some(0));
    assert_eq!(conflict_summary.source_contents, Some(1));
    assert_eq!(conflict_summary.duplicates_skipped, Some(0));
    assert_eq!(conflict_summary.skipped_invalid, Some(1));
    assert_eq!(conflict_summary.conflicts.len(), 1);
    assert!(conflict_summary.conflicts[0].duplicate_in_batch);
    assert!(!conflict_summary.conflicts[0].overwritable);
    assert!(!conflict_summary.conflicts[0].exists);

    let request = ReverseRequest {
        input_path: None,
        json_content: Some(
            json!({
                "accounts": [
                    {"name": "same@example.com", "credentials": {"email": "same@example.com"}},
                    {"name": "same@example.com", "credentials": {"email": "same@example.com"}}
                ]
            })
            .to_string(),
        ),
        output_dir: Some(root.display().to_string()),
        batch_size: None,
        task_id: None,
        prepared_task_id: None,
        overwrite_existing: Some(true),
        source: None,
        output: None,
    };
    let error = inner_sub2api_to_cpa(request).unwrap_err();
    assert!(error.to_string().contains("重复输出路径"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn reverse_export_groups_single_account_files_into_batch_directories() {
    let root = std::env::temp_dir().join(format!(
        "sub2api-reverse-batch-directory-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    let accounts = (0..5)
        .map(|index| {
            json!({
                "name": format!("user{index}@example.com"),
                "credentials": {
                    "email": format!("user{index}@example.com"),
                    "access_token": format!("access-{index}"),
                    "refresh_token": format!("refresh-{index}")
                }
            })
        })
        .collect::<Vec<_>>();

    let request = ReverseRequest {
        input_path: None,
        json_content: Some(json!({ "accounts": accounts }).to_string()),
        output_dir: Some(root.display().to_string()),
        batch_size: Some(2),
        task_id: None,
        prepared_task_id: None,
        overwrite_existing: None,
        source: None,
        output: None,
    };
    let preflight = inner_check_output_conflicts(&OutputConflictRequest {
        task_id: None,
        task: "sub2api_to_cpa".into(),
        convert: None,
        reverse: Some(request.clone()),
        split: None,
        operation: None,
    })
    .unwrap();
    assert_eq!(preflight.accounts, Some(5));
    assert_eq!(preflight.estimated_parts, Some(3));

    let summary = inner_sub2api_to_cpa(request).unwrap();
    assert_eq!(summary.accounts, 5);
    assert_eq!(summary.written, 5);
    assert_eq!(summary.batch_size, Some(2));
    assert_eq!(summary.batches, 3);
    assert_eq!(summary.batch_directories.len(), 3);
    assert!(root
        .join("batch-001")
        .join("user0@example.com.json")
        .exists());
    assert!(root
        .join("batch-002")
        .join("user2@example.com.json")
        .exists());
    assert!(root
        .join("batch-003")
        .join("user4@example.com.json")
        .exists());
    let _ = fs::remove_dir_all(&root);
}
