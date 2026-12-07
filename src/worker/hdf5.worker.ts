/// <reference lib="webworker" />
import type { WorkerRequest, WorkerResponse } from './protocol';

interface Session {
  entity(path: string): unknown;
  attrValues(path: string): unknown;
  value(path: string, selection?: string): unknown;
  searchablePaths(path: string): string[];
}

interface EngineModule {
  default: (input: { module_or_path: string }) => Promise<unknown>;
  Hdf5Session: new (file: Blob) => Session;
}

let session: Session | undefined;

self.onmessage = async (event: MessageEvent<WorkerRequest & { id: number }>) => {
  const { id, ...req } = event.data;
  try {
    const data = await handle(req);
    // Engine values are freshly allocated TypedArrays, so their buffers are safe to transfer.
    const transfer = ArrayBuffer.isView(data) ? [data.buffer as ArrayBuffer] : [];
    reply({ id, ok: true, data }, transfer);
  } catch (error) {
    reply({ id, ok: false, error: error instanceof Error ? error.message : String(error) });
  }
};

async function handle(req: WorkerRequest): Promise<unknown> {
  if (req.type === 'open') {
    const engine = (await import(
      /* @vite-ignore */ `${req.engineBaseUrl}hdf5_pure_wasm.js`
    )) as EngineModule;
    await engine.default({ module_or_path: `${req.engineBaseUrl}hdf5_pure_wasm_bg.wasm` });
    session = new engine.Hdf5Session(req.file);
    return null;
  }
  if (!session) {
    throw new Error('No HDF5 file is open');
  }
  switch (req.type) {
    case 'entity':
      return session.entity(req.path);
    case 'attrValues':
      return session.attrValues(req.path);
    case 'value':
      return widenUint16(session.value(req.path, req.selection));
    case 'searchablePaths':
      return session.searchablePaths(req.path);
  }
}

// H5Web uploads a `Uint16Array` as half-float texture data, so widen `u16` integers to `Float32Array`.
function widenUint16(value: unknown): unknown {
  return value instanceof Uint16Array ? Float32Array.from(value) : value;
}

function reply(msg: WorkerResponse, transfer: Transferable[] = []) {
  self.postMessage(msg, transfer);
}
