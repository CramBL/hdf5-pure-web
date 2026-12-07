export type WorkerRequest =
  | { type: 'open'; engineBaseUrl: string; file: Blob }
  | { type: 'entity'; path: string }
  | { type: 'attrValues'; path: string }
  | { type: 'value'; path: string; selection?: string }
  | { type: 'searchablePaths'; path: string };

export type WorkerResponse =
  | { id: number; ok: true; data: unknown }
  | { id: number; ok: false; error: string };
