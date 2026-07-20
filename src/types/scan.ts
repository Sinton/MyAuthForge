export type ScanRequest = {
  input_path: string;
  recursive: boolean;
  task_id?: string | null;
  batch_size?: number | null;
};

export type ScanSummary = {
  input_path: string;
  json_files: number;
  total_files: number;
  samples: string[];
  by_directory: Record<string, number>;
};
