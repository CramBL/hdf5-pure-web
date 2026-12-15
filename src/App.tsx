import '@h5web/app/styles.css';
import './App.css';

import { App as H5WebApp, type FeedbackContext } from '@h5web/app';
import { useEffect, useState } from 'react';
import { useDropzone } from 'react-dropzone';
import {
  CHANNELS,
  engineLabel,
  fetchCommitsBehind,
  fetchEngineManifest,
  getEngineBaseUrl,
  type EngineChannel,
  type EngineMeta,
  type EngineManifest,
} from './engines';
import { Hdf5PureProvider } from './provider/Hdf5PureProvider';

const REPO_URL = 'https://github.com/CramBL/hdf5-pure-web';
const HDF5_PURE_URL = 'https://github.com/CramBL/hdf5-pure';

export function App() {
  const [file, setFile] = useState<File>();
  const [channel, setChannel] = useState<EngineChannel>('release');
  const [manifest, setManifest] = useState<EngineManifest>({});
  const [error, setError] = useState<string>();
  const [mainBehind, setMainBehind] = useState<number>();

  useEffect(() => {
    fetchEngineManifest()
      .then((m) => {
        setManifest(m);
        if (!m.release && m.main) setChannel('main');
        if (m.main) void fetchCommitsBehind(m.main.sha).then(setMainBehind);
      })
      .catch((err: unknown) => setError(`No WASM engines found: ${String(err)}`));
  }, []);

  const { getRootProps, getInputProps, open, isDragActive } = useDropzone({
    multiple: false,
    noClick: Boolean(file),
    noKeyboard: Boolean(file),
    onDrop: ([accepted]) => accepted && setFile(accepted),
  });

  async function openSample() {
    try {
      const res = await fetch(new URL('samples/sample.h5', document.baseURI));
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      setFile(new File([await res.blob()], 'sample.h5'));
    } catch (err) {
      setError(`Could not load the sample file: ${String(err)}`);
    }
  }

  const engine = manifest[channel];
  const label = (meta: EngineMeta) =>
    engineLabel(meta, meta.channel === 'main' ? mainBehind : undefined);

  return (
    <div className="app">
      <header className="topbar">
        <strong>hdf5-pure viewer</strong>

        <label>
          Engine{' '}
          <select value={channel} onChange={(e) => setChannel(e.target.value as EngineChannel)}>
            {CHANNELS.map((ch) => {
              const meta = manifest[ch];
              return (
                <option key={ch} value={ch} disabled={!meta}>
                  {meta ? label(meta) : `${ch} (not built)`}
                </option>
              );
            })}
          </select>
        </label>

        <button type="button" onClick={open}>
          {file ? 'Open another file' : 'Open HDF5 file'}
        </button>
        {!file && (
          <button type="button" onClick={() => void openSample()}>
            Try a sample file
          </button>
        )}

        {file && (
          <span className="muted">
            {file.name} ({formatBytes(file.size)})
          </span>
        )}
        {error && <span className="error">{error}</span>}

        <span className="spacer" />
        <a href={HDF5_PURE_URL} target="_blank" rel="noreferrer">
          hdf5-pure
        </a>
        <a href={REPO_URL} target="_blank" rel="noreferrer">
          Source
        </a>
      </header>

      <main className="viewer" {...getRootProps()}>
        <input {...getInputProps()} />
        {file && engine ? (
          <Hdf5PureProvider
            key={`${file.name}-${file.lastModified}-${channel}`}
            file={file}
            engineBaseUrl={getEngineBaseUrl(channel)}
          >
            <H5WebApp getFeedbackURL={feedbackUrl(label(engine))} />
          </Hdf5PureProvider>
        ) : (
          <div className="dropzone" data-active={isDragActive}>
            <div>
              <p>
                Drop an HDF5 file here (<code>.h5</code>, <code>.hdf5</code>, <code>.nxs</code>,{' '}
                <code>.mat</code> v7.3), or click to pick one.
              </p>
              <p className="muted">
                Files never leave your browser: they are read on demand by{' '}
                <code>hdf5-pure</code> compiled to WebAssembly.
              </p>
            </div>
          </div>
        )}
      </main>
    </div>
  );
}

function feedbackUrl(engine: string) {
  return ({ filePath, entityPath }: FeedbackContext) => {
    const body = `Engine: ${engine}\nFile: ${filePath}\nEntity: ${entityPath}\n\nWhat happened?\n`;
    return `${REPO_URL}/issues/new?body=${encodeURIComponent(body)}`;
  };
}

function formatBytes(bytes: number): string {
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB'];
  const exp = Math.min(Math.floor(Math.log(Math.max(bytes, 1)) / Math.log(1024)), units.length - 1);
  return `${(bytes / 1024 ** exp).toFixed(exp ? 1 : 0)} ${units[exp]}`;
}
