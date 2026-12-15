export const CHANNELS = ['release', 'main'] as const;
export type EngineChannel = (typeof CHANNELS)[number];

export interface EngineMeta {
  channel: EngineChannel;
  version: string;
  sha: string;
}

export type EngineManifest = Partial<Record<EngineChannel, EngineMeta>>;

export async function fetchEngineManifest(): Promise<EngineManifest> {
  const res = await fetch(new URL('engines/manifest.json', document.baseURI));
  if (!res.ok) {
    throw new Error(`Failed to load engines/manifest.json (${res.status})`);
  }
  return (await res.json()) as EngineManifest;
}

export function getEngineBaseUrl(channel: EngineChannel): string {
  return new URL(`engines/${channel}/`, document.baseURI).href;
}

export function engineLabel(meta: EngineMeta, behind?: number): string {
  if (meta.channel === 'release') return `release ${meta.version}`;
  const label = `main @ ${meta.sha.slice(0, 7)}`;
  if (!behind) return label;
  return `${label} (${behind} commit${behind === 1 ? '' : 's'} behind)`;
}

const COMPARE_API = 'https://api.github.com/repos/CramBL/hdf5-pure/compare';

// Cached per session to stay well under GitHub's unauthenticated rate limit.
export async function fetchCommitsBehind(sha: string): Promise<number | undefined> {
  if (!/^[0-9a-f]{40}$/.test(sha)) return undefined;
  const key = `commits-behind:${sha}`;
  const cached = sessionStorage.getItem(key);
  if (cached !== null) return Number(cached);
  try {
    const res = await fetch(`${COMPARE_API}/${sha}...main`);
    if (!res.ok) return undefined;
    const { ahead_by } = (await res.json()) as { ahead_by: number };
    sessionStorage.setItem(key, String(ahead_by));
    return ahead_by;
  } catch {
    return undefined;
  }
}
