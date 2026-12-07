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

export function engineLabel(meta: EngineMeta): string {
  return meta.channel === 'release'
    ? `release ${meta.version}`
    : `main @ ${meta.sha.slice(0, 7)}`;
}
