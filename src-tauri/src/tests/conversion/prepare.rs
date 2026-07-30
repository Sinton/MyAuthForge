use super::*;

#[test]
fn convert_skips_invalid_auth_files_without_failing_batch() {
    let root = std::env::temp_dir().join(format!(
        "sub2api-convert-invalid-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("good.json"),
        serde_json::to_string(&token_json("good@example.com", "acct-good")).unwrap(),
    )
    .unwrap();
    fs::write(root.join("sub2api.json"), r#"{"accounts":[]}"#).unwrap();

    let summary = inner_convert_to_sub2api(ConvertRequest {
        task_id: None,
        prepared_task_id: None,
        input_paths: vec![root.display().to_string()],
        json_contents: vec![],
        recursive: false,
        output_path: None,
        chunk_size: None,
        output_prefix: None,
        overwrite_existing: None,
        source: None,
        output: None,
    })
    .unwrap();

    let _ = fs::remove_dir_all(&root);
    assert_eq!(summary.accounts, 1);
    assert_eq!(summary.skipped_invalid, 1);
    assert_eq!(summary.issues.len(), 1);
    assert!(summary.json_text.unwrap().contains("good@example.com"));
}

#[test]
fn explicit_conversion_protocol_normalizes_source_and_output() {
    let request = ConvertRequest {
        task_id: None,
        prepared_task_id: None,
        input_paths: vec!["legacy.json".into()],
        json_contents: vec![],
        recursive: false,
        output_path: Some("legacy-output.json".into()),
        chunk_size: None,
        output_prefix: None,
        overwrite_existing: None,
        source: Some(ConvertSource::Inline {
            contents: vec![NamedJsonContent {
                name: "inline.json".into(),
                content: serde_json::to_string(&token_json("typed@example.com", "acct-typed"))
                    .unwrap(),
            }],
        }),
        output: Some(ConvertOutput::ChunkedFiles {
            prefix: "typed-output".into(),
            chunk_size: 25,
        }),
    }
    .normalized();

    assert!(request.input_paths.is_empty());
    assert_eq!(request.json_contents.len(), 1);
    assert!(!request.recursive);
    assert_eq!(request.output_path, None);
    assert_eq!(request.chunk_size, Some(25));
    assert_eq!(request.output_prefix.as_deref(), Some("typed-output"));
}

#[test]
fn explicit_conflict_operation_and_structured_errors_are_supported() {
    let request = ConvertRequest {
        task_id: None,
        prepared_task_id: None,
        input_paths: vec![],
        json_contents: vec![],
        recursive: false,
        output_path: None,
        chunk_size: None,
        output_prefix: None,
        overwrite_existing: None,
        source: Some(ConvertSource::Inline {
            contents: vec![NamedJsonContent {
                name: "inline.json".into(),
                content: serde_json::to_string(&token_json("operation@example.com", "acct-op"))
                    .unwrap(),
            }],
        }),
        output: Some(ConvertOutput::Text),
    };
    let summary = inner_check_output_conflicts(&OutputConflictRequest {
        task_id: None,
        task: String::new(),
        convert: None,
        reverse: None,
        split: None,
        operation: Some(OutputConflictOperation::ConvertToSub2api(request)),
    })
    .unwrap();

    assert_eq!(summary.accounts, Some(1));
    assert!(summary.conflicts.is_empty());

    let error = CommandError::from(anyhow::Error::from(DomainError::conflict(
        "output_conflict",
        "文案变化不应影响错误分类",
    )));
    assert_eq!(error.code, "output_conflict");
    assert_eq!(error.category, ErrorCategory::Conflict);
    assert!(!error.retryable);
}

#[test]
fn prepared_convert_source_is_reused_without_parsing_input_twice() {
    let root = std::env::temp_dir().join(format!(
        "sub2api-prepared-convert-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let input = root.join("account.json");
    let output = root.join("sub2api.json");
    fs::write(
        &input,
        serde_json::to_string(&token_json("prepared@example.com", "acct-prepared")).unwrap(),
    )
    .unwrap();

    let manager = PreparedTaskManager::default();
    let request = ConvertRequest {
        task_id: Some("prepared-convert".into()),
        prepared_task_id: None,
        input_paths: vec![input.display().to_string()],
        json_contents: vec![],
        recursive: false,
        output_path: Some(output.display().to_string()),
        chunk_size: None,
        output_prefix: None,
        overwrite_existing: None,
        source: None,
        output: None,
    };
    let preflight = inner_check_output_conflicts_with_cancellation(
        &OutputConflictRequest {
            task_id: Some("prepared-preflight".into()),
            task: String::new(),
            convert: None,
            reverse: None,
            split: None,
            operation: Some(OutputConflictOperation::ConvertToSub2api(request.clone())),
        },
        None,
        None,
        Some(&manager),
    )
    .unwrap();
    let prepared_task_id = preflight.prepared_task_id.unwrap();

    fs::remove_file(&input).unwrap();
    let mut execution = request;
    execution.prepared_task_id = Some(prepared_task_id);
    let summary =
        inner_convert_to_sub2api_with_cancellation(execution, None, None, Some(&manager)).unwrap();

    assert_eq!(summary.accounts, 1);
    assert!(output.exists());
    let output_json: Value = serde_json::from_str(&fs::read_to_string(&output).unwrap()).unwrap();
    assert_eq!(output_json["accounts"].as_array().unwrap().len(), 1);
    let _ = fs::remove_dir_all(&root);
}
