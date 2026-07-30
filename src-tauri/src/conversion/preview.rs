use super::effective_chunk_size;
use crate::events::{emit_task_progress, task_id_or_default, PREVIEW_PROGRESS_EVENT};
use crate::prepared::{
    prepare_sub2api_source, single_source_fingerprint, PreparedKind, PreparedTaskManager,
};
use crate::tasks::ensure_task_active;
use crate::{
    PreviewSub2apiRequest, Sub2apiPreviewSummary, TaskCancellation, TaskProgressEvent,
    MAX_CHUNK_SIZE,
};
use anyhow::Result;
use tauri::AppHandle;

#[cfg(test)]
pub(crate) fn inner_preview_sub2api(request: PreviewSub2apiRequest) -> Sub2apiPreviewSummary {
    inner_preview_sub2api_with_cancellation(request, None, None, None).unwrap_or_else(|error| {
        Sub2apiPreviewSummary {
            prepared_task_id: None,
            accounts: 0,
            chunk_size: crate::DEFAULT_CHUNK_SIZE,
            estimated_parts: 0,
            source: "none".into(),
            output_prefix: None,
            issues: vec![error.to_string()],
        }
    })
}

pub(crate) fn inner_preview_sub2api_with_cancellation(
    request: PreviewSub2apiRequest,
    app: Option<&AppHandle>,
    cancellation: Option<&TaskCancellation>,
    prepared_tasks: Option<&PreparedTaskManager>,
) -> Result<Sub2apiPreviewSummary> {
    ensure_task_active(cancellation)?;
    let task_id = task_id_or_default(&request.task_id, "preview");
    emit_task_progress(
        app,
        PREVIEW_PROGRESS_EVENT,
        TaskProgressEvent {
            task_id: task_id.clone(),
            phase: "parsing".into(),
            processed: 0,
            total: 1,
            counts: std::collections::BTreeMap::new(),
            message: "正在读取 Sub2API 来源".into(),
            performance: None,
        },
    );
    let mut issues = Vec::new();
    let source = if request
        .json_content
        .as_deref()
        .is_some_and(|value| !value.trim().is_empty())
    {
        "inline".to_string()
    } else if request
        .input_path
        .as_deref()
        .is_some_and(|value| !value.trim().is_empty())
    {
        "file".to_string()
    } else {
        "none".to_string()
    };
    let chunk_size = effective_chunk_size(Some(request.chunk_size));
    if request.chunk_size == 0 {
        issues.push("每片账号数必须大于 0".to_string());
    }
    if request.chunk_size > MAX_CHUNK_SIZE {
        issues.push(format!(
            "每片账号数最大为 {MAX_CHUNK_SIZE}，执行时会按 {MAX_CHUNK_SIZE} 处理"
        ));
    }

    let mut accounts = 0usize;
    let mut prepared_task_id = None;
    let mut cleanup_prepared = None;
    if source == "none" {
        issues.push("需要提供 Sub2API 文件或 JSON 内容".to_string());
    } else {
        let fingerprint = single_source_fingerprint(
            request.input_path.as_deref(),
            request.json_content.as_deref(),
        );
        let prepared = if let (Some(manager), Some(id)) =
            (prepared_tasks, request.prepared_task_id.as_deref())
        {
            manager
                .get(id, PreparedKind::Sub2api, fingerprint)
                .inspect(|_| {
                    prepared_task_id = Some(id.to_string());
                })
        } else {
            prepare_sub2api_source(
                request.input_path.as_deref(),
                request.json_content.as_deref(),
                &task_id,
                app,
                cancellation,
                PREVIEW_PROGRESS_EVENT,
            )
            .and_then(|task| {
                if let Some(manager) = prepared_tasks {
                    let id = manager.insert(task, &task_id)?;
                    prepared_task_id = Some(id.clone());
                    manager.get(&id, PreparedKind::Sub2api, fingerprint)
                } else {
                    cleanup_prepared = Some(task.clone());
                    Ok(task)
                }
            })
        };
        match prepared {
            Ok(prepared) => {
                accounts = prepared.accounts;
                if accounts == 0 {
                    issues.push("accounts 数组为空，执行后不会生成分片文件".to_string());
                }
            }
            Err(error) => issues.push(error.to_string()),
        }
    }

    let estimated_parts = if accounts == 0 {
        0
    } else {
        accounts.div_ceil(chunk_size)
    };

    ensure_task_active(cancellation)?;
    let summary = Sub2apiPreviewSummary {
        prepared_task_id,
        accounts,
        chunk_size,
        estimated_parts,
        source,
        output_prefix: request
            .output_prefix
            .filter(|value| !value.trim().is_empty()),
        issues,
    };
    if let Some(prepared) = cleanup_prepared {
        prepared.cleanup();
    }
    emit_task_progress(
        app,
        PREVIEW_PROGRESS_EVENT,
        TaskProgressEvent {
            task_id,
            phase: "completed".into(),
            processed: 1,
            total: 1,
            counts: std::collections::BTreeMap::from([
                ("accounts".into(), summary.accounts),
                ("parts".into(), summary.estimated_parts),
            ]),
            message: format!("预览完成：{} 个账号", summary.accounts),
            performance: None,
        },
    );
    Ok(summary)
}
