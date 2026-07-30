use super::*;

#[test]
fn write_transaction_preserves_existing_output_until_commit() {
    let root = std::env::temp_dir().join(format!(
        "sub2api-write-transaction-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let output = root.join("output.json");
    fs::write(&output, "old").unwrap();

    {
        let mut transaction = crate::transaction::WriteTransaction::new("rollback-test");
        transaction.stage_bytes(&output, b"new").unwrap();
    }
    assert_eq!(fs::read_to_string(&output).unwrap(), "old");

    let mut transaction = crate::transaction::WriteTransaction::new("commit-test");
    transaction.stage_bytes(&output, b"new").unwrap();
    transaction.commit().unwrap();
    assert_eq!(fs::read_to_string(&output).unwrap(), "new");
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn convert_large_auth_directory_chunks_at_300_even_when_requested_larger() {
    let root =
        std::env::temp_dir().join(format!("sub2api-convert-large-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    for index in 0..610 {
        let email = format!("person{index}@example.com");
        let account_id = format!("acct-{index}");
        fs::write(
            root.join(format!("{index:04}.json")),
            serde_json::to_string(&token_json(&email, &account_id)).unwrap(),
        )
        .unwrap();
    }

    let output_prefix = root.join("out").join("sub2api-large");
    let preflight = inner_check_output_conflicts(&OutputConflictRequest {
        task_id: None,
        task: "convert_to_sub2api".into(),
        convert: Some(ConvertRequest {
            task_id: None,
            prepared_task_id: None,
            input_paths: vec![root.display().to_string()],
            json_contents: vec![],
            recursive: false,
            output_path: None,
            chunk_size: Some(500),
            output_prefix: Some(output_prefix.display().to_string()),
            overwrite_existing: None,
            source: None,
            output: None,
        }),
        reverse: None,
        split: None,
        operation: None,
    })
    .unwrap();
    assert_eq!(preflight.accounts, Some(610));
    assert_eq!(preflight.estimated_parts, Some(3));

    let summary = inner_convert_to_sub2api(ConvertRequest {
        task_id: None,
        prepared_task_id: None,
        input_paths: vec![root.display().to_string()],
        json_contents: vec![],
        recursive: false,
        output_path: None,
        chunk_size: Some(500),
        output_prefix: Some(output_prefix.display().to_string()),
        overwrite_existing: None,
        source: None,
        output: None,
    })
    .unwrap();

    assert_eq!(summary.accounts, 610);
    assert_eq!(summary.part_files.len(), 3);
    assert!(summary.output_path.is_none());
    assert!(summary.json_text.is_none());
    for part in &summary.part_files {
        let data: Value = serde_json::from_str(&fs::read_to_string(part).unwrap()).unwrap();
        assert!(data["accounts"].as_array().unwrap().len() <= MAX_CHUNK_SIZE);
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn convert_large_single_file_does_not_split_implicitly() {
    let root = std::env::temp_dir().join(format!(
        "sub2api-convert-single-large-test-{}",
        std::process::id()
    ));
    let input_dir = root.join("input");
    let output = root.join("single.json");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&input_dir).unwrap();
    for index in 0..301 {
        fs::write(
            input_dir.join(format!("{index:04}.json")),
            serde_json::to_string(&token_json(
                &format!("single{index}@example.com"),
                &format!("acct-single-{index}"),
            ))
            .unwrap(),
        )
        .unwrap();
    }

    let summary = inner_convert_to_sub2api(ConvertRequest {
        task_id: None,
        prepared_task_id: None,
        input_paths: vec![input_dir.display().to_string()],
        json_contents: vec![],
        recursive: false,
        output_path: Some(output.display().to_string()),
        chunk_size: None,
        output_prefix: None,
        overwrite_existing: None,
        source: None,
        output: None,
    })
    .unwrap();

    assert_eq!(summary.accounts, 301);
    assert_eq!(
        summary.output_path.as_deref(),
        Some(output.to_string_lossy().as_ref())
    );
    assert!(summary.part_files.is_empty());
    assert!(summary.json_text.is_none());
    assert!(output.exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn convert_page_json_rejects_more_than_memory_limit() {
    let json_contents = (0..=MAX_IN_MEMORY_CONVERT_ACCOUNTS)
        .map(|index| NamedJsonContent {
            name: format!("memory-{index}.json"),
            content: serde_json::to_string(&token_json(
                &format!("memory{index}@example.com"),
                &format!("acct-memory-{index}"),
            ))
            .unwrap(),
        })
        .collect();

    let error = inner_convert_to_sub2api(ConvertRequest {
        task_id: None,
        prepared_task_id: None,
        input_paths: vec![],
        json_contents,
        recursive: false,
        output_path: None,
        chunk_size: None,
        output_prefix: None,
        overwrite_existing: None,
        source: None,
        output: None,
    })
    .unwrap_err();
    assert!(error.to_string().contains("页面 JSON 最多支持"));
}

#[test]
fn output_conflicts_detect_existing_convert_output_and_require_confirmation() {
    let root = std::env::temp_dir().join(format!(
        "sub2api-convert-conflict-test-{}",
        std::process::id()
    ));
    let input_dir = root.join("input");
    let output = root.join("out.json");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&input_dir).unwrap();
    fs::write(
        input_dir.join("good.json"),
        serde_json::to_string(&token_json("conflict@example.com", "acct-conflict")).unwrap(),
    )
    .unwrap();
    fs::write(&output, "{}").unwrap();

    let make_request = |overwrite_existing| ConvertRequest {
        task_id: None,
        prepared_task_id: None,
        input_paths: vec![input_dir.display().to_string()],
        json_contents: vec![],
        recursive: false,
        output_path: Some(output.display().to_string()),
        chunk_size: None,
        output_prefix: None,
        overwrite_existing,
        source: None,
        output: None,
    };

    let conflict_summary = inner_check_output_conflicts(&OutputConflictRequest {
        task_id: None,
        task: "convert_to_sub2api".into(),
        convert: Some(make_request(None)),
        reverse: None,
        split: None,
        operation: None,
    })
    .unwrap();
    assert_eq!(conflict_summary.checked_paths, 1);
    assert_eq!(conflict_summary.accounts, Some(1));
    assert_eq!(conflict_summary.estimated_parts, None);
    assert_eq!(conflict_summary.source_files, Some(1));
    assert_eq!(conflict_summary.source_contents, Some(0));
    assert_eq!(conflict_summary.duplicates_skipped, Some(0));
    assert_eq!(conflict_summary.skipped_invalid, Some(0));
    assert_eq!(conflict_summary.conflicts.len(), 1);
    assert!(conflict_summary.conflicts[0].exists);

    let error = inner_convert_to_sub2api(make_request(None)).unwrap_err();
    assert!(error.to_string().contains("输出路径存在冲突"));
    let summary = inner_convert_to_sub2api(make_request(Some(true))).unwrap();
    assert_eq!(summary.accounts, 1);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn output_conflicts_detect_existing_split_part() {
    let root = std::env::temp_dir().join(format!(
        "sub2api-split-conflict-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let input = root.join("accounts.json");
    let prefix = root.join("chunk");
    fs::write(
        &input,
        json!({
            "accounts": [
                {"name": "a@example.com"},
                {"name": "b@example.com"},
                {"name": "c@example.com"}
            ],
            "proxies": []
        })
        .to_string(),
    )
    .unwrap();
    fs::write(root.join("chunk-part01.json"), "{}").unwrap();

    let make_request = |overwrite_existing| SplitRequest {
        task_id: None,
        prepared_task_id: None,
        input_path: Some(input.display().to_string()),
        json_content: None,
        chunk_size: 2,
        output_prefix: Some(prefix.display().to_string()),
        overwrite_existing,
        source: None,
        output: None,
    };
    let conflict_summary = inner_check_output_conflicts(&OutputConflictRequest {
        task_id: None,
        task: "split_sub2api".into(),
        convert: None,
        reverse: None,
        split: Some(make_request(None)),
        operation: None,
    })
    .unwrap();
    assert_eq!(conflict_summary.checked_paths, 2);
    assert_eq!(conflict_summary.conflicts.len(), 1);
    assert!(conflict_summary.conflicts[0]
        .path
        .ends_with("chunk-part01.json"));

    let error = inner_split_sub2api(make_request(None)).unwrap_err();
    assert!(error.to_string().contains("输出路径存在冲突"));
    assert_eq!(
        inner_split_sub2api(make_request(Some(true)))
            .unwrap()
            .part_files
            .len(),
        2
    );
    let _ = fs::remove_dir_all(&root);
}
