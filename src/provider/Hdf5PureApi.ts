import {
  DataProviderApi,
  DTypeClass,
  type ArrayShape,
  type AttributeValues,
  type BuiltInExporter,
  type Dataset,
  type DType,
  type Entity,
  type ExportFormat,
  type ExportURL,
  type ProvidedEntity,
  type ScalarShape,
} from '@h5web/app';
import type { WorkerRequest, WorkerResponse } from '../worker/protocol';

interface Job {
  id: number;
  req: WorkerRequest;
  signal?: AbortSignal;
  resolve: (data: unknown) => void;
  reject: (err: unknown) => void;
}

/**
 * H5Web data provider backed by an hdf5-pure WASM engine in a Web Worker.
 *
 * The worker blocks while it reads, so requests are queued here and sent one at a time:
 * a request aborted while still queued (e.g. a slider scrubbed past it) is never sent.
 */
export class Hdf5PureApi extends DataProviderApi {
  private readonly worker: Worker;
  private readonly queue: Job[] = [];
  private inFlight: Job | undefined;
  private nextId = 1;

  public constructor(file: File, engineBaseUrl: string) {
    super(file.name);
    this.worker = new Worker(new URL('../worker/hdf5.worker.ts', import.meta.url), {
      type: 'module',
    });
    this.worker.onmessage = (event: MessageEvent<WorkerResponse>) => this.settle(event.data);
    this.worker.onerror = (event) => this.fail(new Error(event.message || 'HDF5 worker crashed'));
    void this.call({ type: 'open', engineBaseUrl, file }).catch(() => undefined);
  }

  public override async getEntity(path: string): Promise<ProvidedEntity> {
    const raw = (await this.call({ type: 'entity', path })) as ProvidedEntity & RawEntity;
    return reviveEntity(raw);
  }

  public override async getAttrValues(entity: Entity): Promise<AttributeValues> {
    return (await this.call({ type: 'attrValues', path: entity.path })) as AttributeValues;
  }

  public override getValue(
    dataset: Dataset<ScalarShape | ArrayShape>,
    selection?: string,
    abortSignal?: AbortSignal,
  ): Promise<unknown> {
    return this.call({ type: 'value', path: dataset.path, selection }, abortSignal);
  }

  public override async getSearchablePaths(path: string): Promise<string[]> {
    return (await this.call({ type: 'searchablePaths', path })) as string[];
  }

  public override getExportURL(
    _format: ExportFormat,
    _dataset: Dataset,
    _selection?: string,
    builtInExporter?: BuiltInExporter,
  ): ExportURL | undefined {
    return builtInExporter && (async () => new Blob([builtInExporter()]));
  }

  public dispose(): void {
    this.worker.terminate();
    this.fail(new Error('HDF5 file closed'));
  }

  private call(req: WorkerRequest, signal?: AbortSignal): Promise<unknown> {
    return new Promise((resolve, reject) => {
      if (signal?.aborted) {
        reject(signal.reason);
        return;
      }
      this.queue.push({ id: this.nextId++, req, signal, resolve, reject });
      this.pump();
    });
  }

  private pump(): void {
    while (!this.inFlight && this.queue.length > 0) {
      const job = this.queue.shift()!;
      if (job.signal?.aborted) {
        job.reject(job.signal.reason);
        continue;
      }
      this.inFlight = job;
      this.worker.postMessage({ ...job.req, id: job.id });
    }
  }

  private settle(msg: WorkerResponse): void {
    const job = this.inFlight;
    if (!job || job.id !== msg.id) {
      return;
    }
    this.inFlight = undefined;
    if (msg.ok) {
      job.resolve(msg.data);
    } else {
      job.reject(new Error(msg.error));
    }
    this.pump();
  }

  private fail(err: Error): void {
    for (const job of [this.inFlight, ...this.queue.splice(0)]) {
      job?.reject(err);
    }
    this.inFlight = undefined;
  }
}

// The engine sends compound fields and enum mappings as [key, value] pairs.
interface RawEntity {
  attributes: { type: DType }[];
  type?: DType;
  children?: RawEntity[];
}

function reviveEntity<T extends RawEntity>(raw: T): T {
  return {
    ...raw,
    attributes: raw.attributes.map((attr) => ({ ...attr, type: reviveType(attr.type) })),
    ...(raw.type && { type: reviveType(raw.type) }),
    ...(raw.children && { children: raw.children.map(reviveEntity) }),
  };
}

function reviveType(type: DType): DType {
  switch (type.class) {
    case DTypeClass.Compound:
      return {
        ...type,
        fields: new Map(
          (type.fields as unknown as [string, DType][]).map(([name, t]) => [name, reviveType(t)]),
        ),
      };
    case DTypeClass.Enum:
      return {
        ...type,
        mapping: Object.fromEntries(type.mapping as unknown as [number, string][]),
      };
    case DTypeClass.Array:
    case DTypeClass.VLen:
      return { ...type, base: reviveType(type.base) };
    default:
      return type;
  }
}
