use crate::{
    AuthFileRecord, AuthRegistryRequest, CommandError, ConvertOutput, ConvertRequest,
    ConvertSource, ConvertSummary, ErrorCategory, InspectActionFilter, InspectBulkMoveRequest,
    InspectBulkPreview, InspectBulkPreviewRequest, InspectProcessFilter, InspectRequest,
    InspectResult, InspectResultBatchEvent, InspectResultPage, InspectResultPageRequest,
    InspectSummary, NamedJsonContent, OutputConflictItem, OutputConflictOperation,
    OutputConflictRequest, OutputConflictSummary, PreviewSub2apiRequest, ProtocolManifest,
    ReverseOutput, ReverseRequest, ReverseSummary, SingleJsonSource, SplitOutput, SplitRequest,
    SplitSummary, Sub2apiPreviewSummary, TaskKind, TaskOutcome, TaskPerformanceMetrics,
    TaskProgressEvent, TaskSnapshot, TaskStatus, TrashMoveItem, TrashMoveRequest, TrashMoveSummary,
};
use ts_rs::{Config, TS};

const GENERATED_HEADER: &str = concat!(
    "// This file is generated from Rust protocol types. Do not edit manually.\n",
    "// Run `pnpm generate:protocol` after changing a Tauri request, response, event, or error.\n",
);

pub fn generated_typescript_contract() -> String {
    let config = Config::new().with_large_int("number");
    let declarations = [
        declaration::<NamedJsonContent>(&config),
        declaration::<ConvertSource>(&config),
        declaration::<SingleJsonSource>(&config),
        declaration::<ConvertOutput>(&config),
        declaration::<ReverseOutput>(&config),
        declaration::<SplitOutput>(&config),
        declaration::<AuthRegistryRequest>(&config),
        declaration::<ConvertRequest>(&config),
        declaration::<ReverseRequest>(&config),
        declaration::<SplitRequest>(&config),
        declaration::<PreviewSub2apiRequest>(&config),
        declaration::<OutputConflictOperation>(&config),
        declaration::<OutputConflictRequest>(&config),
        declaration::<InspectRequest>(&config),
        declaration::<InspectProcessFilter>(&config),
        declaration::<InspectActionFilter>(&config),
        declaration::<InspectResultPageRequest>(&config),
        declaration::<InspectBulkPreviewRequest>(&config),
        declaration::<InspectBulkMoveRequest>(&config),
        declaration::<TrashMoveRequest>(&config),
        declaration::<ConvertSummary>(&config),
        declaration::<ReverseSummary>(&config),
        declaration::<SplitSummary>(&config),
        declaration::<Sub2apiPreviewSummary>(&config),
        declaration::<OutputConflictItem>(&config),
        declaration::<OutputConflictSummary>(&config),
        declaration::<InspectResult>(&config),
        declaration::<InspectSummary>(&config),
        declaration::<InspectResultPage>(&config),
        declaration::<InspectBulkPreview>(&config),
        declaration::<TaskPerformanceMetrics>(&config),
        declaration::<TaskProgressEvent>(&config),
        declaration::<InspectResultBatchEvent>(&config),
        declaration::<TrashMoveItem>(&config),
        declaration::<TrashMoveSummary>(&config),
        declaration::<AuthFileRecord>(&config),
        declaration::<TaskKind>(&config),
        declaration::<TaskStatus>(&config),
        declaration::<TaskOutcome>(&config),
        declaration::<TaskSnapshot>(&config),
        declaration::<ErrorCategory>(&config),
        declaration::<CommandError>(&config),
        declaration::<ProtocolManifest>(&config),
    ];
    format!("{GENERATED_HEADER}\n{}\n", declarations.join("\n\n"))
}

fn declaration<T: TS>(config: &Config) -> String {
    format!("export {}", T::decl(config))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_typescript_contract_is_current() {
        let committed = include_str!("../../src/generated/tauri-contract.ts").replace("\r\n", "\n");
        assert_eq!(
            committed,
            generated_typescript_contract(),
            "Rust/TypeScript 协议字段已变化，请运行 pnpm generate:protocol"
        );
    }
}
