use super::*;
use crate::CommandError;
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_NONCE: AtomicU64 = AtomicU64::new(1);

#[test]
fn paginates_results_in_recommendation_and_email_order() {
    let (cache, root) = test_cache();
    cache.begin("inspect-page").unwrap();
    cache
        .append(
            "inspect-page",
            &[
                result("z@example.com", "available"),
                result("c@example.com", "deactivated"),
                result("b@example.com", "expired"),
                result("a@example.com", "exhausted"),
                result("d@example.com", "disabled"),
            ],
        )
        .unwrap();
    cache
        .complete("inspect-page", BTreeMap::from([("available".into(), 1)]))
        .unwrap();

    let first = cache.page(request("inspect-page", 1, 2)).unwrap();
    let second = cache.page(request("inspect-page", 2, 2)).unwrap();
    assert_eq!(first.total, 5);
    assert_eq!(first.total_pages, 3);
    assert_eq!(emails(&first), vec!["c@example.com", "a@example.com"]);
    assert_eq!(emails(&second), vec!["d@example.com", "z@example.com"]);

    cleanup(cache, root);
}

#[test]
fn applies_process_and_action_filters() {
    let (cache, root) = test_cache();
    cache.begin("inspect-filter").unwrap();
    cache
        .append(
            "inspect-filter",
            &[
                result("keep@example.com", "available"),
                result("pending@example.com", "pending"),
                result("expired@example.com", "expired"),
                result("disabled@example.com", "disabled"),
            ],
        )
        .unwrap();
    cache.complete("inspect-filter", BTreeMap::new()).unwrap();

    let mut needs_request = request("inspect-filter", 1, 20);
    needs_request.process_filter = Some(InspectProcessFilter::Needs);
    let needs = cache.page(needs_request).unwrap();
    assert_eq!(needs.total, 2);

    let mut relogin_request = request("inspect-filter", 1, 20);
    relogin_request.action_filter = Some(InspectActionFilter::Relogin);
    let relogin = cache.page(relogin_request).unwrap();
    assert_eq!(emails(&relogin), vec!["expired@example.com"]);

    cleanup(cache, root);
}

#[test]
fn previews_and_verifies_server_side_bulk_selection() {
    let (cache, root) = test_cache();
    cache.begin("inspect-bulk").unwrap();
    let first = result("first@example.com", "expired");
    let mut second = result("second@example.com", "invalidated");
    second.path = first.path.clone();
    cache
        .append(
            "inspect-bulk",
            &[
                first.clone(),
                second,
                result("keep@example.com", "available"),
            ],
        )
        .unwrap();
    cache.complete("inspect-bulk", BTreeMap::new()).unwrap();

    let preview = cache
        .preview_bulk_move(InspectBulkPreviewRequest {
            task_id: "inspect-bulk".into(),
            process_filter: Some(InspectProcessFilter::All),
            action_filter: InspectActionFilter::Relogin,
        })
        .unwrap();
    assert_eq!(preview.matching_results, 2);
    assert_eq!(preview.movable_files, 1);
    assert_eq!(preview.skipped_results, 1);
    assert_eq!(preview.sample_accounts.len(), 2);

    let request = InspectBulkMoveRequest {
        task_id: preview.task_id.clone(),
        process_filter: Some(preview.process_filter),
        action_filter: preview.action_filter,
        trash_dir: root.join("trash").display().to_string(),
        expected_count: preview.movable_files,
        selection_token: preview.selection_token.clone(),
    };
    assert_eq!(cache.bulk_move_paths(&request).unwrap(), vec![first.path]);

    let mut stale_request = request;
    stale_request.selection_token = "stale".into();
    assert_eq!(
        error_code(cache.bulk_move_paths(&stale_request).unwrap_err()),
        "inspect_bulk_selection_changed"
    );

    cleanup(cache, root);
}

#[test]
fn rejects_active_cache_and_invalid_page_size() {
    let (cache, root) = test_cache();
    cache.begin("inspect-active").unwrap();
    cache
        .append("inspect-active", &[result("a@example.com", "available")])
        .unwrap();

    assert_eq!(
        error_code(cache.page(request("inspect-active", 1, 20)).unwrap_err()),
        "inspect_result_cache_not_ready"
    );
    cache.complete("inspect-active", BTreeMap::new()).unwrap();
    assert_eq!(
        error_code(
            cache
                .page(request("inspect-active", 1, MAX_RESULT_PAGE_SIZE + 1))
                .unwrap_err()
        ),
        "invalid_result_page_size"
    );

    cleanup(cache, root);
}

#[test]
fn aborts_and_expires_completed_entries() {
    let (cache, root) = test_cache();
    cache.begin("inspect-abort").unwrap();
    cache.abort("inspect-abort");
    assert_eq!(
        error_code(cache.page(request("inspect-abort", 1, 20)).unwrap_err()),
        "inspect_result_cache_expired"
    );

    cache.begin("inspect-expire").unwrap();
    cache.complete("inspect-expire", BTreeMap::new()).unwrap();
    {
        let mut store = cache.store();
        store
            .entries
            .get_mut("inspect-expire")
            .unwrap()
            .last_accessed_at = Instant::now() - RESULT_CACHE_TTL;
    }
    assert_eq!(
        error_code(cache.page(request("inspect-expire", 1, 20)).unwrap_err()),
        "inspect_result_cache_expired"
    );

    cleanup(cache, root);
}

#[test]
fn never_evicts_an_active_result_writer() {
    let (cache, root) = test_cache();
    for index in 0..MAX_RESULT_TASKS {
        cache.begin(&format!("active-{index}")).unwrap();
    }
    let error = cache.begin("active-overflow").unwrap_err();
    assert_eq!(error_code(error), "inspect_result_cache_capacity_reached");

    cache.complete("active-0", BTreeMap::new()).unwrap();
    cache.begin("active-replacement").unwrap();
    cache
        .append(
            "active-replacement",
            &[result("replacement@example.com", "available")],
        )
        .unwrap();

    cleanup(cache, root);
}

#[test]
fn restores_completed_results_after_process_restart() {
    let (cache, root) = test_cache();
    cache.begin("inspect-restored").unwrap();
    cache
        .append(
            "inspect-restored",
            &[
                result("keep@example.com", "available"),
                result("expired@example.com", "expired"),
            ],
        )
        .unwrap();
    cache
        .complete(
            "inspect-restored",
            BTreeMap::from([("available".into(), 1), ("expired".into(), 1)]),
        )
        .unwrap();
    drop(cache);

    let restored = InspectResultCache::new(root.clone());
    {
        let store = restored.store();
        let entry = store.entries.get("inspect-restored").unwrap();
        assert!(entry.needs_reindex);
        assert!(entry.index.is_empty());
    }
    let page = restored.page(request("inspect-restored", 1, 20)).unwrap();
    assert_eq!(page.total, 2);
    assert_eq!(
        emails(&page),
        vec!["keep@example.com", "expired@example.com"]
    );
    assert_eq!(page.counts["available"], 1);

    cleanup(restored, root);
}

fn test_cache() -> (InspectResultCache, PathBuf) {
    let nonce = TEST_NONCE.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "sub2api-inspect-cache-test-{}-{nonce}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    (InspectResultCache::new(root.clone()), root)
}

fn cleanup(cache: InspectResultCache, root: PathBuf) {
    drop(cache);
    let _ = fs::remove_dir_all(root);
}

fn request(task_id: &str, page: usize, page_size: usize) -> InspectResultPageRequest {
    InspectResultPageRequest {
        task_id: task_id.into(),
        page,
        page_size,
        process_filter: None,
        action_filter: None,
    }
}

fn emails(page: &InspectResultPage) -> Vec<&str> {
    page.results
        .iter()
        .map(|item| item.email.as_str())
        .collect()
}

fn error_code(error: anyhow::Error) -> String {
    CommandError::from(error).code
}

fn result(email: &str, group: &str) -> InspectResult {
    InspectResult {
        auth_index: format!("auth-{email}"),
        name: email.into(),
        provider: "codex".into(),
        email: email.into(),
        account_id: format!("account-{email}"),
        source: "file".into(),
        path: format!("C:/auth/{email}.json"),
        size: 1,
        modtime: "2026-08-01T00:00:00Z".into(),
        status: "ready".into(),
        status_message: "ready".into(),
        disabled: false,
        unavailable: false,
        account_type: None,
        plan_type: None,
        account: None,
        last_refresh: None,
        expires_at: None,
        group: group.into(),
        used_percent: None,
        primary_used_percent: None,
        primary_reset_at: None,
        secondary_used_percent: None,
        secondary_reset_at: None,
        reason: group.into(),
        status_code: None,
        refresh_status: None,
        refresh_message: None,
        error_type: None,
        error_code: None,
        diagnostic_message: None,
        raw_response: None,
    }
}
