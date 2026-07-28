use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct NamedJsonContent {
    pub name: String,
    pub content: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConvertSource {
    Files { paths: Vec<String>, recursive: bool },
    Inline { contents: Vec<NamedJsonContent> },
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SingleJsonSource {
    File { path: String },
    Inline { content: String },
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConvertOutput {
    Text,
    SingleFile { path: String },
    ChunkedFiles { prefix: String, chunk_size: usize },
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReverseOutput {
    Text,
    PerAccountFiles {
        directory: String,
    },
    BatchedDirectories {
        directory: String,
        batch_size: usize,
    },
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SplitOutput {
    Memory,
    Files { prefix: String },
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AuthRegistryRequest {
    pub input_path: String,
    pub recursive: bool,
    pub task_id: Option<String>,
    pub batch_size: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ConvertRequest {
    #[serde(default)]
    pub task_id: Option<String>,
    #[serde(default)]
    pub prepared_task_id: Option<String>,
    #[serde(default)]
    pub input_paths: Vec<String>,
    #[serde(default)]
    pub json_contents: Vec<NamedJsonContent>,
    #[serde(default)]
    pub recursive: bool,
    #[serde(default)]
    pub output_path: Option<String>,
    #[serde(default)]
    pub chunk_size: Option<usize>,
    #[serde(default)]
    pub output_prefix: Option<String>,
    #[serde(default)]
    pub overwrite_existing: Option<bool>,
    #[serde(default)]
    pub source: Option<ConvertSource>,
    #[serde(default)]
    pub output: Option<ConvertOutput>,
}

impl ConvertRequest {
    pub(crate) fn normalized(mut self) -> Self {
        if let Some(source) = self.source.clone() {
            match source {
                ConvertSource::Files { paths, recursive } => {
                    self.input_paths = paths;
                    self.json_contents.clear();
                    self.recursive = recursive;
                }
                ConvertSource::Inline { contents } => {
                    self.input_paths.clear();
                    self.json_contents = contents;
                    self.recursive = false;
                }
            }
        }
        if let Some(output) = self.output.clone() {
            match output {
                ConvertOutput::Text => {
                    self.output_path = None;
                    self.chunk_size = None;
                    self.output_prefix = None;
                }
                ConvertOutput::SingleFile { path } => {
                    self.output_path = Some(path);
                    self.chunk_size = None;
                    self.output_prefix = None;
                }
                ConvertOutput::ChunkedFiles { prefix, chunk_size } => {
                    self.output_path = None;
                    self.chunk_size = Some(chunk_size);
                    self.output_prefix = Some(prefix);
                }
            }
        }
        self
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ReverseRequest {
    #[serde(default)]
    pub input_path: Option<String>,
    #[serde(default)]
    pub json_content: Option<String>,
    #[serde(default)]
    pub output_dir: Option<String>,
    #[serde(default)]
    pub batch_size: Option<usize>,
    #[serde(default)]
    pub task_id: Option<String>,
    #[serde(default)]
    pub prepared_task_id: Option<String>,
    #[serde(default)]
    pub overwrite_existing: Option<bool>,
    #[serde(default)]
    pub source: Option<SingleJsonSource>,
    #[serde(default)]
    pub output: Option<ReverseOutput>,
}

impl ReverseRequest {
    pub(crate) fn normalized(mut self) -> Self {
        if let Some(source) = self.source.clone() {
            match source {
                SingleJsonSource::File { path } => {
                    self.input_path = Some(path);
                    self.json_content = None;
                }
                SingleJsonSource::Inline { content } => {
                    self.input_path = None;
                    self.json_content = Some(content);
                }
            }
        }
        if let Some(output) = self.output.clone() {
            match output {
                ReverseOutput::Text => {
                    self.output_dir = None;
                    self.batch_size = None;
                }
                ReverseOutput::PerAccountFiles { directory } => {
                    self.output_dir = Some(directory);
                    self.batch_size = None;
                }
                ReverseOutput::BatchedDirectories {
                    directory,
                    batch_size,
                } => {
                    self.output_dir = Some(directory);
                    self.batch_size = Some(batch_size);
                }
            }
        }
        self
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SplitRequest {
    #[serde(default)]
    pub task_id: Option<String>,
    #[serde(default)]
    pub prepared_task_id: Option<String>,
    #[serde(default)]
    pub input_path: Option<String>,
    #[serde(default)]
    pub json_content: Option<String>,
    #[serde(default)]
    pub chunk_size: usize,
    #[serde(default)]
    pub output_prefix: Option<String>,
    #[serde(default)]
    pub overwrite_existing: Option<bool>,
    #[serde(default)]
    pub source: Option<SingleJsonSource>,
    #[serde(default)]
    pub output: Option<SplitOutput>,
}

impl SplitRequest {
    pub(crate) fn normalized(mut self) -> Self {
        if let Some(source) = self.source.clone() {
            match source {
                SingleJsonSource::File { path } => {
                    self.input_path = Some(path);
                    self.json_content = None;
                }
                SingleJsonSource::Inline { content } => {
                    self.input_path = None;
                    self.json_content = Some(content);
                }
            }
        }
        if let Some(output) = self.output.clone() {
            self.output_prefix = match output {
                SplitOutput::Memory => None,
                SplitOutput::Files { prefix } => Some(prefix),
            };
        }
        self
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PreviewSub2apiRequest {
    #[serde(default)]
    pub task_id: Option<String>,
    #[serde(default)]
    pub prepared_task_id: Option<String>,
    #[serde(default)]
    pub input_path: Option<String>,
    #[serde(default)]
    pub json_content: Option<String>,
    pub chunk_size: usize,
    #[serde(default)]
    pub output_prefix: Option<String>,
    #[serde(default)]
    pub source: Option<SingleJsonSource>,
}

impl PreviewSub2apiRequest {
    pub(crate) fn normalized(mut self) -> Self {
        if let Some(source) = self.source.clone() {
            match source {
                SingleJsonSource::File { path } => {
                    self.input_path = Some(path);
                    self.json_content = None;
                }
                SingleJsonSource::Inline { content } => {
                    self.input_path = None;
                    self.json_content = Some(content);
                }
            }
        }
        self
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(tag = "kind", content = "request", rename_all = "snake_case")]
pub enum OutputConflictOperation {
    ConvertToSub2api(ConvertRequest),
    Sub2apiToCpa(ReverseRequest),
    SplitSub2api(SplitRequest),
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct OutputConflictRequest {
    #[serde(default)]
    pub task_id: Option<String>,
    #[serde(default)]
    pub task: String,
    #[serde(default)]
    pub convert: Option<ConvertRequest>,
    #[serde(default)]
    pub reverse: Option<ReverseRequest>,
    #[serde(default)]
    pub split: Option<SplitRequest>,
    #[serde(default)]
    pub operation: Option<OutputConflictOperation>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct InspectRequest {
    pub input_paths: Vec<String>,
    pub json_contents: Vec<NamedJsonContent>,
    pub recursive: bool,
    pub proxy: Option<String>,
    pub timeout_secs: Option<u64>,
    pub concurrency: Option<usize>,
    pub threshold_percent: Option<f64>,
    pub task_id: Option<String>,
    pub batch_size: Option<usize>,
    #[serde(default)]
    pub stream_results_only: Option<bool>,
    #[serde(default)]
    pub emit_result_batches: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct InspectResultPageRequest {
    pub task_id: String,
    #[serde(default = "default_page")]
    pub page: usize,
    #[serde(default = "default_page_size")]
    pub page_size: usize,
    #[serde(default)]
    pub process_filter: Option<String>,
    #[serde(default)]
    pub action_filter: Option<String>,
}

fn default_page() -> usize {
    1
}

fn default_page_size() -> usize {
    50
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TrashMoveRequest {
    pub paths: Vec<String>,
    pub trash_dir: String,
}
