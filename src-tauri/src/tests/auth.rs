use super::*;

#[test]
fn metadata_accepts_cpa_expiry_without_refresh_token() {
    let value = token_json("person@example.com", "acct-1");
    let record = auth_record_from_value(
        &value,
        "auth.json",
        Path::new("auth.json"),
        (7146, String::new()),
        Utc.timestamp_opt(0, 0).single().unwrap(),
    );

    assert_eq!(record.email, "person@example.com");
    assert_eq!(record.provider, "codex");
    assert_eq!(record.status, "ready");
    assert!(record
        .expires_at
        .unwrap()
        .starts_with("2999-07-14T01:19:56"));

    let parsed = parse_token_json(
        &serde_json::to_string(&value).unwrap(),
        "auth.json",
        Utc.timestamp_opt(0, 0).single().unwrap(),
    )
    .unwrap();
    assert_eq!(parsed.email, "person@example.com");
    assert_eq!(parsed.account_id, "acct-1");
}
#[test]
fn metadata_resolves_plan_type_without_using_provider_type() {
    let mut value = token_json_without_plan("k12@example.com", "acct-k12");
    value["access_token"] = json!(fake_jwt(json!({
        "exp": 32_503_680_000_i64,
        AUTH_CLAIM_KEY: {
            "chatgpt_account_id": "acct-k12",
            "chatgpt_plan_type": "k12"
        }
    })));

    let record = auth_record_from_value(
        &value,
        "k12.json",
        Path::new("k12.json"),
        (7146, String::new()),
        Utc.timestamp_opt(0, 0).single().unwrap(),
    );

    assert_eq!(record.provider, "codex");
    assert_eq!(record.plan_type.as_deref(), Some("k12"));
    assert_eq!(record.account_type.as_deref(), Some("k12"));

    let parsed = parse_token_json(
        &serde_json::to_string(&value).unwrap(),
        "k12.json",
        Utc.timestamp_opt(0, 0).single().unwrap(),
    )
    .unwrap();
    assert_eq!(
        parsed.account["credentials"]["plan_type"].as_str(),
        Some("k12")
    );
}

#[test]
fn metadata_supports_plan_type_variants_and_ignores_codex_type() {
    let now = Utc.timestamp_opt(0, 0).single().unwrap();

    let mut root_plan = token_json_without_plan("root-plan@example.com", "acct-root-plan");
    root_plan["planType"] = json!("K12");
    let root_record = auth_record_from_value(
        &root_plan,
        "root-plan.json",
        Path::new("root-plan.json"),
        (7146, String::new()),
        now,
    );
    assert_eq!(root_record.plan_type.as_deref(), Some("k12"));

    let mut snake_plan = token_json_without_plan("snake-plan@example.com", "acct-snake-plan");
    snake_plan["plan_type"] = json!("k12");
    let snake_record = auth_record_from_value(
        &snake_plan,
        "snake-plan.json",
        Path::new("snake-plan.json"),
        (7146, String::new()),
        now,
    );
    assert_eq!(snake_record.plan_type.as_deref(), Some("k12"));

    let mut id_token_plan = token_json_without_plan("id-plan@example.com", "acct-id-plan");
    id_token_plan["id_token"] = json!(fake_jwt(json!({
        "email": "id-plan@example.com",
        "plan_type": "k12"
    })));
    let id_record = auth_record_from_value(
        &id_token_plan,
        "id-plan.json",
        Path::new("id-plan.json"),
        (7146, String::new()),
        now,
    );
    assert_eq!(id_record.plan_type.as_deref(), Some("k12"));

    let no_plan = token_json_without_plan("no-plan@example.com", "acct-no-plan");
    let no_plan_record = auth_record_from_value(
        &no_plan,
        "no-plan.json",
        Path::new("no-plan.json"),
        (7146, String::new()),
        now,
    );
    assert_eq!(no_plan_record.provider, "codex");
    assert_eq!(no_plan_record.plan_type, None);
    assert_eq!(no_plan_record.account_type, None);
}

#[test]
fn strict_inspection_accepts_refresh_token_without_access_token() {
    let mut value = token_json("refresh-only@example.com", "acct-refresh-only");
    value.as_object_mut().unwrap().remove("access_token");
    value["rt"] = json!("refresh-token");
    value["expired"] = json!("2000-01-01 00:00:00 +0000");

    let parsed = parse_token_json(
        &serde_json::to_string(&value).unwrap(),
        "refresh-only.json",
        Utc.timestamp_opt(0, 0).single().unwrap(),
    )
    .unwrap();

    assert_eq!(parsed.access_token, "");
    assert_eq!(parsed.refresh_token, "refresh-token");
    assert_eq!(parsed.account_id, "acct-refresh-only");
}

#[test]
fn metadata_falls_back_to_email_from_k12_file_name() {
    let mut value = token_json("ignored@example.com", "acct-file-name");
    value.as_object_mut().unwrap().remove("email");
    value.as_object_mut().unwrap().remove("id_token");
    let path = Path::new("CatherineChandler3378+2fd2csfv@outlook.com.k12.json");

    let record = auth_record_from_value(
        &value,
        path.to_string_lossy().as_ref(),
        path,
        (10, String::new()),
        Utc.timestamp_opt(0, 0).single().unwrap(),
    );
    let parsed = parse_token_json(
        &serde_json::to_string(&value).unwrap(),
        path.to_string_lossy().as_ref(),
        Utc.timestamp_opt(0, 0).single().unwrap(),
    )
    .unwrap();

    assert_eq!(record.email, "CatherineChandler3378+2fd2csfv@outlook.com");
    assert_eq!(parsed.email, "CatherineChandler3378+2fd2csfv@outlook.com");
}

#[test]
fn metadata_marks_disabled_auth_files() {
    let mut value = token_json("disabled@example.com", "acct-disabled");
    value["disabled"] = json!(true);
    let record = auth_record_from_value(
        &value,
        "disabled.json",
        Path::new("disabled.json"),
        (10, String::new()),
        Utc.timestamp_opt(0, 0).single().unwrap(),
    );

    assert_eq!(record.status, "disabled");
    assert!(record.unavailable);
}

#[test]
fn metadata_rejects_sub2api_export_as_auth_file() {
    let value = json!({ "accounts": [] });
    let record = auth_record_from_value(
        &value,
        "sub2api.json",
        Path::new("sub2api.json"),
        (10, String::new()),
        Utc.timestamp_opt(0, 0).single().unwrap(),
    );

    assert_eq!(record.status, "invalid");
    assert!(record.status_message.contains("Sub2API"));
}

#[tokio::test]
async fn load_auth_directory_returns_counts_without_result_payload() {
    let root = std::env::temp_dir().join(format!(
        "sub2api-auth-load-summary-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("a.json"),
        serde_json::to_string(&token_json("a@example.com", "acct-a")).unwrap(),
    )
    .unwrap();
    fs::write(
        root.join("b.json"),
        serde_json::to_string(&token_json("b@example.com", "acct-b")).unwrap(),
    )
    .unwrap();

    let summary = inner_load_auth_directory(
        AuthRegistryRequest {
            input_path: root.display().to_string(),
            recursive: false,
            task_id: None,
            batch_size: None,
        },
        None,
    )
    .await
    .unwrap();

    let _ = fs::remove_dir_all(&root);
    assert_eq!(summary.total, 2);
    assert_eq!(summary.counts.get("pending"), Some(&2));
    assert!(summary.results.is_empty());
}

#[test]
fn registry_keeps_gmail_aliases_with_same_account_id() {
    let root = std::env::temp_dir().join(format!(
        "sub2api-auth-registry-alias-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("chatgpt_1_20260704T012354Z.json"),
        serde_json::to_string(&token_json("ti.miwowhorahora10086@gmail.com", "acct-same")).unwrap(),
    )
    .unwrap();
    fs::write(
        root.join("chatgpt_1_20260704T012651Z.json"),
        serde_json::to_string(&token_json("timi.wowhorahora10086@gmail.com", "acct-same")).unwrap(),
    )
    .unwrap();

    let entries = build_auth_registry(
        &[root.display().to_string()],
        false,
        Utc.timestamp_opt(0, 0).single().unwrap(),
        false,
    )
    .unwrap();
    let duplicate_count = entries
        .iter()
        .filter(|entry| entry.record.status == "duplicate")
        .count();

    let _ = fs::remove_dir_all(&root);
    assert_eq!(entries.len(), 2);
    assert_eq!(duplicate_count, 0);
    assert!(entries.iter().all(|entry| entry.record.status == "ready"));
}

#[test]
fn registry_keeps_same_email_when_local_auth_index_differs() {
    let root = std::env::temp_dir().join(format!(
        "sub2api-auth-registry-same-email-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(
        root.join("a.json"),
        serde_json::to_string(&token_json("same@example.com", "acct-same")).unwrap(),
    )
    .unwrap();
    fs::write(
        root.join("b.json"),
        serde_json::to_string(&token_json("same@example.com", "acct-same")).unwrap(),
    )
    .unwrap();

    let entries = build_auth_registry(
        &[root.display().to_string()],
        false,
        Utc.timestamp_opt(0, 0).single().unwrap(),
        false,
    )
    .unwrap();
    let duplicate_count = entries
        .iter()
        .filter(|entry| entry.record.status == "duplicate")
        .count();

    let _ = fs::remove_dir_all(&root);
    assert_eq!(entries.len(), 2);
    assert_eq!(duplicate_count, 0);
    assert!(entries.iter().all(|entry| entry.record.status == "ready"));
    assert_ne!(entries[0].record.auth_index, entries[1].record.auth_index);
}

#[test]
fn registry_marks_duplicate_auth_index() {
    let root = std::env::temp_dir().join(format!(
        "sub2api-auth-registry-auth-index-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let mut first = token_json("first@example.com", "acct-first");
    first["auth_index"] = json!("shared-auth-index");
    let mut second = token_json("second@example.com", "acct-second");
    second["auth_index"] = json!("shared-auth-index");
    fs::write(root.join("a.json"), serde_json::to_string(&first).unwrap()).unwrap();
    fs::write(root.join("b.json"), serde_json::to_string(&second).unwrap()).unwrap();

    let entries = build_auth_registry(
        &[root.display().to_string()],
        false,
        Utc.timestamp_opt(0, 0).single().unwrap(),
        false,
    )
    .unwrap();
    let duplicate_count = entries
        .iter()
        .filter(|entry| entry.record.status == "duplicate")
        .count();
    let duplicate = entries
        .iter()
        .find(|entry| entry.record.status == "duplicate")
        .unwrap();

    let _ = fs::remove_dir_all(&root);
    assert_eq!(entries.len(), 2);
    assert_eq!(duplicate_count, 1);
    assert!(duplicate.record.status_message.contains("auth_index"));
    assert!(duplicate
        .record
        .status_message
        .contains("shared-auth-index"));
    assert!(duplicate.record.status_message.contains("首次文件"));
    assert!(duplicate
        .record
        .status_message
        .contains("不是因为重复选择目录"));
}
