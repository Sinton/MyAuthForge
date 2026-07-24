use super::*;
use crate::auth::*;
use crate::auth_registry::*;
use crate::codex::*;
use crate::codex_classifier::*;
use crate::conversion::*;
use crate::conversion_plan::*;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{TimeZone, Utc};
use reqwest::Client;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

fn fake_jwt(claims: Value) -> String {
    let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"none","typ":"JWT"}"#);
    let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap());
    format!("{header}.{payload}.")
}

fn token_json(email: &str, account_id: &str) -> Value {
    let access_token = fake_jwt(json!({
        "exp": 32_503_680_000_i64,
        AUTH_CLAIM_KEY: {
            "chatgpt_account_id": account_id,
            "chatgpt_plan_type": "team"
        }
    }));
    let id_token = fake_jwt(json!({
        "exp": 32_503_680_000_i64,
        "email": email
    }));
    json!({
        "type": "codex",
        "email": email,
        "expired": "2999-07-14 09:19:56 +0800",
        "id_token": id_token,
        "account_id": account_id,
        "access_token": access_token,
        "last_refresh": "2999-07-01T00:00:00Z"
    })
}

fn token_json_without_plan(email: &str, account_id: &str) -> Value {
    let access_token = fake_jwt(json!({
        "exp": 32_503_680_000_i64,
        AUTH_CLAIM_KEY: {
            "chatgpt_account_id": account_id
        }
    }));
    let id_token = fake_jwt(json!({
        "exp": 32_503_680_000_i64,
        "email": email
    }));
    json!({
        "type": "codex",
        "email": email,
        "expired": "2999-07-14 09:19:56 +0800",
        "id_token": id_token,
        "account_id": account_id,
        "access_token": access_token,
        "last_refresh": "2999-07-01T00:00:00Z"
    })
}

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
        input_paths: vec![root.display().to_string()],
        json_contents: vec![],
        recursive: false,
        output_path: None,
        chunk_size: None,
        output_prefix: None,
        overwrite_existing: None,
    })
    .unwrap();

    let _ = fs::remove_dir_all(&root);
    assert_eq!(summary.accounts, 1);
    assert_eq!(summary.skipped_invalid, 1);
    assert_eq!(summary.issues.len(), 1);
    assert!(summary.json_text.unwrap().contains("good@example.com"));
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
        task: "convert_to_sub2api".into(),
        convert: Some(ConvertRequest {
            input_paths: vec![root.display().to_string()],
            json_contents: vec![],
            recursive: false,
            output_path: None,
            chunk_size: Some(500),
            output_prefix: Some(output_prefix.display().to_string()),
            overwrite_existing: None,
        }),
        reverse: None,
        split: None,
    })
    .unwrap();
    assert_eq!(preflight.accounts, Some(610));
    assert_eq!(preflight.estimated_parts, Some(3));

    let summary = inner_convert_to_sub2api(ConvertRequest {
        input_paths: vec![root.display().to_string()],
        json_contents: vec![],
        recursive: false,
        output_path: None,
        chunk_size: Some(500),
        output_prefix: Some(output_prefix.display().to_string()),
        overwrite_existing: None,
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
        input_paths: vec![input_dir.display().to_string()],
        json_contents: vec![],
        recursive: false,
        output_path: Some(output.display().to_string()),
        chunk_size: None,
        output_prefix: None,
        overwrite_existing: None,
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
        input_paths: vec![],
        json_contents,
        recursive: false,
        output_path: None,
        chunk_size: None,
        output_prefix: None,
        overwrite_existing: None,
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
        input_paths: vec![input_dir.display().to_string()],
        json_contents: vec![],
        recursive: false,
        output_path: Some(output.display().to_string()),
        chunk_size: None,
        output_prefix: None,
        overwrite_existing,
    };

    let conflict_summary = inner_check_output_conflicts(&OutputConflictRequest {
        task: "convert_to_sub2api".into(),
        convert: Some(make_request(None)),
        reverse: None,
        split: None,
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
        input_path: Some(input.display().to_string()),
        json_content: None,
        chunk_size: 2,
        output_prefix: Some(prefix.display().to_string()),
        overwrite_existing,
    };
    let conflict_summary = inner_check_output_conflicts(&OutputConflictRequest {
        task: "split_sub2api".into(),
        convert: None,
        reverse: None,
        split: Some(make_request(None)),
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
        task: "sub2api_to_cpa".into(),
        convert: None,
        reverse: Some(ReverseRequest {
            input_path: None,
            json_content: Some(input),
            output_dir: Some(root.display().to_string()),
            batch_size: None,
            task_id: None,
            overwrite_existing: None,
        }),
        split: None,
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
    assert!(!conflict_summary.conflicts[0].exists);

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
        overwrite_existing: None,
    };
    let preflight = inner_check_output_conflicts(&OutputConflictRequest {
        task: "sub2api_to_cpa".into(),
        convert: None,
        reverse: Some(request.clone()),
        split: None,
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
        input_path: Some(input.display().to_string()),
        json_content: None,
        chunk_size: 2,
        output_prefix: Some(root.join("part").display().to_string()),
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
        input_path: None,
        json_content: Some("{not-json".into()),
        chunk_size: 50,
        output_prefix: None,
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
        input_path: None,
        json_content: Some(r#"{"accounts":[]}"#.into()),
        chunk_size: 0,
        output_prefix: None,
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
            input_path: None,
            json_content: Some(
                json!({
                    "accounts": (0..610).map(|index| json!({"name": format!("u{index}@example.com")})).collect::<Vec<_>>()
                })
                .to_string(),
            ),
            chunk_size: 500,
            output_prefix: None,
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
fn trash_move_moves_json_without_deleting_content() {
    let root = std::env::temp_dir().join(format!("sub2api-trash-test-{}", std::process::id()));
    let trash = root.join("废纸箱");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let source = root.join("auth.json");
    fs::write(
        &source,
        serde_json::to_string(&token_json("trash@example.com", "acct-trash")).unwrap(),
    )
    .unwrap();

    let summary = inner_move_auth_files_to_trash(TrashMoveRequest {
        paths: vec![source.display().to_string()],
        trash_dir: trash.display().to_string(),
    })
    .unwrap();

    let destination = PathBuf::from(summary.results[0].destination.as_ref().unwrap());
    assert_eq!(summary.moved, 1);
    assert!(!source.exists());
    assert!(destination.exists());
    assert!(destination.starts_with(&trash));

    let _ = fs::remove_dir_all(&root);
}

#[tokio::test]
async fn inspection_refreshes_after_expired_usage_401() {
    let id_token = fake_jwt(json!({
        "email": "person@example.com",
        AUTH_CLAIM_KEY: {
            "chatgpt_account_id": "acct-1"
        }
    }));
    let base_url = start_mock_http_server(vec![
        http_json_response(
            401,
            r#"{"message":"Provided authentication token is expired. Please try signing in again."}"#,
        ),
        http_json_response(
            200,
            &json!({
                "access_token": "new-access-token",
                "refresh_token": "new-refresh-token",
                "id_token": id_token,
                "token_type": "Bearer",
                "expires_in": 3600
            })
            .to_string(),
        ),
        http_json_response(
            200,
            r#"{"rate_limit":{"primary_window":{"used_percent":25,"reset_at":"2026-07-06T00:00:00Z"},"secondary_window":{"used_percent":10,"reset_at":"2026-07-13T00:00:00Z"}}}"#,
        ),
    ]);
    let mut value = token_json("person@example.com", "acct-1");
    value["refresh_token"] = json!("refresh-token");
    let token = parse_token_json(
        &serde_json::to_string(&value).unwrap(),
        "auth.json",
        Utc.timestamp_opt(0, 0).single().unwrap(),
    )
    .unwrap();
    let client = Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();

    let result = inspect_one_account_with_urls(
        &client,
        token,
        100.0,
        &format!("{base_url}/usage"),
        &format!("{base_url}/oauth/token"),
    )
    .await;

    assert_eq!(result.group, "available");
    assert_eq!(result.status_code, Some(200));
    assert_eq!(result.refresh_status.as_deref(), Some("success"));
    assert_eq!(result.refresh_message.as_deref(), Some("本次临时刷新成功"));
    assert_eq!(result.used_percent, Some(25.0));
}

#[tokio::test]
async fn inspection_uses_usage_plan_type_over_local_metadata() {
    let base_url = start_mock_http_server(vec![http_json_response(
        200,
        r#"{"plan_type":"team","rate_limit":{"primary_window":{"used_percent":25,"reset_at":"2026-07-06T00:00:00Z"},"secondary_window":{"used_percent":10,"reset_at":"2026-07-13T00:00:00Z"}}}"#,
    )]);
    let mut value = token_json_without_plan("usage-plan@example.com", "acct-usage-plan");
    value["plan_type"] = json!("k12");
    let token = parse_token_json(
        &serde_json::to_string(&value).unwrap(),
        "usage-plan.json",
        Utc.timestamp_opt(0, 0).single().unwrap(),
    )
    .unwrap();
    let client = Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();

    let result = inspect_one_account_with_urls(
        &client,
        token,
        100.0,
        &format!("{base_url}/usage"),
        &format!("{base_url}/oauth/token"),
    )
    .await;

    assert_eq!(result.group, "available");
    assert_eq!(result.plan_type.as_deref(), Some("team"));
    assert_eq!(result.account_type.as_deref(), Some("team"));
}

#[tokio::test]
async fn inspection_marks_reauth_when_refresh_fails() {
    let base_url = start_mock_http_server(vec![
        http_json_response(
            401,
            r#"{"message":"Your authentication token has been invalidated. Please try signing in again."}"#,
        ),
        http_json_response(
            400,
            r#"{"error":"invalid_grant","code":"refresh_token_reused"}"#,
        ),
    ]);
    let mut value = token_json("person@example.com", "acct-1");
    value["refresh_token"] = json!("refresh-token");
    let token = parse_token_json(
        &serde_json::to_string(&value).unwrap(),
        "auth.json",
        Utc.timestamp_opt(0, 0).single().unwrap(),
    )
    .unwrap();
    let client = Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();

    let result = inspect_one_account_with_urls(
        &client,
        token,
        100.0,
        &format!("{base_url}/usage"),
        &format!("{base_url}/oauth/token"),
    )
    .await;

    assert_eq!(result.group, "invalidated");
    assert_eq!(result.status_code, Some(401));
    assert_eq!(result.refresh_status.as_deref(), Some("failed"));
    assert_eq!(result.error_code.as_deref(), Some("token_invalidated"));
    assert_eq!(result.error_type.as_deref(), Some("refresh_failed"));
    assert!(result
        .raw_response
        .as_deref()
        .unwrap_or_default()
        .contains("invalidated"));
    assert!(result.reason.contains("刷新失败，需重新登录"));
}

#[test]
fn classify_codex_exposes_specific_upstream_diagnostics() {
    let invalidated_body = json!({
        "error": {
            "type": "authentication_error",
            "message": "Your authentication token has been invalidated. Please try signing in again."
        }
    });
    let invalidated_text = invalidated_body.to_string();
    let invalidated = classify_codex(401, &invalidated_body, &invalidated_text, 100.0);
    assert_eq!(invalidated.group, "invalidated");
    assert_eq!(
        invalidated.reason,
        "接口返回 401，认证令牌已失效，建议重新登录账号"
    );
    assert_eq!(
        invalidated.diagnostic.error_type.as_deref(),
        Some("authentication_error")
    );
    assert_eq!(
        invalidated.diagnostic.error_code.as_deref(),
        Some("token_invalidated")
    );
    assert!(invalidated
        .diagnostic
        .raw_response
        .as_deref()
        .unwrap_or_default()
        .contains("invalidated"));

    let expired_body = json!({
        "message": "Provided authentication token is expired. Please try signing in again."
    });
    let expired_text = expired_body.to_string();
    let expired = classify_codex(401, &expired_body, &expired_text, 100.0);
    assert_eq!(expired.group, "expired");
    assert_eq!(expired.reason, "接口返回 401，登录已过期，建议重新登录账号");
    assert_eq!(
        expired.diagnostic.error_code.as_deref(),
        Some("token_expired")
    );

    let deactivated_body = json!({
        "error": {
            "code": "deactivated_workspace",
            "message": "Workspace is deactivated"
        }
    });
    let deactivated_text = deactivated_body.to_string();
    let deactivated = classify_codex(402, &deactivated_body, &deactivated_text, 100.0);
    assert_eq!(deactivated.group, "deactivated");
    assert_eq!(
        deactivated.reason,
        "接口返回 402，工作区已停用，建议删除账号"
    );
    assert_eq!(
        deactivated.diagnostic.error_code.as_deref(),
        Some("deactivated_workspace")
    );

    let quota_body = json!({
        "error": {
            "code": "payment_required",
            "message": "limit reached"
        }
    });
    let quota_text = quota_body.to_string();
    let quota = classify_codex(402, &quota_body, &quota_text, 100.0);
    assert_eq!(quota.group, "exhausted");
    assert_eq!(quota.reason, "接口返回 HTTP 402，额度已耗尽，建议禁用账号");
    assert_eq!(
        quota.diagnostic.error_code.as_deref(),
        Some("payment_required")
    );

    let rate_limit_body = json!({
        "error": {
            "code": "usage_limit_reached",
            "message": "rate limit reached"
        }
    });
    let rate_limit_text = rate_limit_body.to_string();
    let rate_limit = classify_codex(429, &rate_limit_body, &rate_limit_text, 100.0);
    assert_eq!(rate_limit.group, "exhausted");
    assert_eq!(
        rate_limit.reason,
        "接口返回 429，用量或频率达到限制，建议禁用账号"
    );
    assert_eq!(
        rate_limit.diagnostic.error_code.as_deref(),
        Some("usage_limit_reached")
    );

    let fallback_body = json!({
        "error": {
            "type": "server_error",
            "message": "bad gateway"
        }
    });
    let fallback_text = fallback_body.to_string();
    let fallback = classify_codex(503, &fallback_body, &fallback_text, 100.0);
    assert_eq!(fallback.group, "error");
    assert_eq!(fallback.reason, "接口返回 HTTP 503，建议查看原始响应");
    assert_eq!(
        fallback.diagnostic.error_type.as_deref(),
        Some("server_error")
    );
    assert_eq!(fallback.diagnostic.error_code.as_deref(), Some("http_503"));
}

#[test]
fn classify_codex_keeps_short_window_threshold_when_weekly_available() {
    let short_window_body = json!({
        "rate_limit": {
            "allowed": false,
            "limit_reached": true,
            "primary_window": {
                "used_percent": 100,
                "reset_at": "2026-07-07T05:49:00Z"
            },
            "secondary_window": {
                "used_percent": 17,
                "reset_at": "2026-07-14T00:49:00Z"
            }
        }
    });
    let short_window_text = short_window_body.to_string();
    let short_window = classify_codex(200, &short_window_body, &short_window_text, 100.0);

    assert_eq!(short_window.group, "available");
    assert_eq!(
        short_window.reason,
        "5 小时额度达到阈值，但周额度仍可用，暂不禁用账号"
    );
    assert_eq!(short_window.used_percent, Some(100.0));
    assert_eq!(short_window.usage.primary_used_percent, Some(100.0));
    assert_eq!(short_window.usage.secondary_used_percent, Some(17.0));

    let weekly_body = json!({
        "rate_limit": {
            "primary_window": {
                "used_percent": 18
            },
            "secondary_window": {
                "used_percent": 100
            }
        }
    });
    let weekly_text = weekly_body.to_string();
    let weekly = classify_codex(200, &weekly_body, &weekly_text, 100.0);

    assert_eq!(weekly.group, "exhausted");
    assert_eq!(weekly.reason, "周额度达到阈值，建议禁用账号");
    assert_eq!(weekly.usage.secondary_used_percent, Some(100.0));
}

fn start_mock_http_server(responses: Vec<String>) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        for response in responses {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut buffer = [0_u8; 8192];
            let _ = std::io::Read::read(&mut stream, &mut buffer);
            let _ = std::io::Write::write_all(&mut stream, response.as_bytes());
        }
    });
    format!("http://{address}")
}

fn http_json_response(status_code: u16, body: &str) -> String {
    let status_text = match status_code {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        _ => "OK",
    };
    format!(
            "HTTP/1.1 {status_code} {status_text}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
}
