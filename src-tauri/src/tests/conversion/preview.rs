use super::*;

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
