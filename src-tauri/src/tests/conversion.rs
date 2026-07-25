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

#[test]
fn preview_sub2api_counts_accounts_from_file_without_writing() {
    let root =
        std::env::temp_dir().join(format!("sub2api-preview-file-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let input = root.join("accounts.json");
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

    let summary = inner_preview_sub2api(PreviewSub2apiRequest {
        task_id: None,
        prepared_task_id: None,
        input_path: Some(input.display().to_string()),
        json_content: None,
        chunk_size: 2,
        output_prefix: Some(root.join("part").display().to_string()),
        source: None,
    });

    let _ = fs::remove_dir_all(&root);
    assert_eq!(summary.source, "file");
    assert_eq!(summary.accounts, 3);
    assert_eq!(summary.chunk_size, 2);
    assert_eq!(summary.estimated_parts, 2);
    assert!(summary.issues.is_empty());
}

#[test]
fn preview_sub2api_reports_inline_json_errors_without_failing_command() {
    let summary = inner_preview_sub2api(PreviewSub2apiRequest {
        task_id: None,
        prepared_task_id: None,
        input_path: None,
        json_content: Some("{not-json".into()),
        chunk_size: 50,
        output_prefix: None,
        source: None,
    });

    assert_eq!(summary.source, "inline");
    assert_eq!(summary.accounts, 0);
    assert_eq!(summary.estimated_parts, 0);
    assert!(summary
        .issues
        .iter()
        .any(|issue| issue.contains("JSON 解析失败")));
}

#[test]
fn preview_sub2api_validates_empty_accounts_and_chunk_size() {
    let summary = inner_preview_sub2api(PreviewSub2apiRequest {
        task_id: None,
        prepared_task_id: None,
        input_path: None,
        json_content: Some(r#"{"accounts":[]}"#.into()),
        chunk_size: 0,
        output_prefix: None,
        source: None,
    });

    assert_eq!(summary.source, "inline");
    assert_eq!(summary.accounts, 0);
    assert_eq!(summary.chunk_size, DEFAULT_CHUNK_SIZE);
    assert!(summary
        .issues
        .iter()
        .any(|issue| issue.contains("每片账号数必须大于 0")));
    assert!(summary
        .issues
        .iter()
        .any(|issue| issue.contains("accounts 数组为空")));
}

#[test]
fn preview_sub2api_clamps_chunk_size_to_maximum() {
    let summary = inner_preview_sub2api(PreviewSub2apiRequest {
            task_id: None,
            prepared_task_id: None,
            input_path: None,
            json_content: Some(
                json!({
                    "accounts": (0..610).map(|index| json!({"name": format!("u{index}@example.com")})).collect::<Vec<_>>()
                })
                .to_string(),
            ),
            chunk_size: 500,
            output_prefix: None,
            source: None,
        });

    assert_eq!(summary.accounts, 610);
    assert_eq!(summary.chunk_size, MAX_CHUNK_SIZE);
    assert_eq!(summary.estimated_parts, 3);
    assert!(summary
        .issues
        .iter()
        .any(|issue| issue.contains("每片账号数最大")));
}

#[test]
fn preview_sub2api_streams_eighty_thousand_accounts() {
    let root =
        std::env::temp_dir().join(format!("sub2api-preview-80k-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let input = root.join("accounts-80k.json");
    let mut writer = BufWriter::new(fs::File::create(&input).unwrap());
    writer.write_all(br#"{"proxies":[],"accounts":["#).unwrap();
    for index in 0..80_000usize {
        if index > 0 {
            writer.write_all(b",").unwrap();
        }
        write!(
            writer,
            r#"{{"name":"user{index}@example.com","credentials":{{"email":"user{index}@example.com"}}}}"#
        )
        .unwrap();
    }
    writer.write_all(b"]}").unwrap();
    writer.flush().unwrap();

    let summary = inner_preview_sub2api(PreviewSub2apiRequest {
        task_id: None,
        prepared_task_id: None,
        input_path: Some(input.display().to_string()),
        json_content: None,
        chunk_size: 300,
        output_prefix: None,
        source: None,
    });

    assert_eq!(summary.accounts, 80_000);
    assert_eq!(summary.estimated_parts, 267);
    assert!(summary.issues.is_empty());
    let _ = fs::remove_dir_all(&root);
}
