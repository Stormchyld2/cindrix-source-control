import type { MappingSummary, RemoteRepo } from './types';

/** Normalise a GitHub URL or owner/name to a lower-case `owner/name` key, or null when it is not a GitHub address. */
export function slugOf(urlOrSlug: string | null | undefined): string | null {
  if (!urlOrSlug) return null;
  let u = urlOrSlug.trim();
  const m = /^(?:https?:\/\/(?:[^@/]+@)?github\.com\/|ssh:\/\/git@github\.com\/|git@github\.com:)(.+)$/i.exec(u);
  if (m) u = m[1];
  u = u.replace(/\/+$/, '').replace(/\.git$/i, '');
  const parts = u.split('/');
  if (parts.length !== 2 || !parts[0] || !parts[1]) return null;
  return u.toLowerCase();
}

/** Remote identity of a local workspace: derived from its remote URL, never from the local folder name. */
export function identityOf(m: Pick<MappingSummary, 'remote_full_name' | 'remote_url'>): string | null {
  return slugOf(m.remote_url) ?? slugOf(m.remote_full_name);
}

/** The GitHub repository a workspace belongs to, if the signed-in account can see it. */
export function remoteFor(m: Pick<MappingSummary, 'remote_full_name' | 'remote_url'>, repos: RemoteRepo[]): RemoteRepo | null {
  const id = identityOf(m);
  if (!id) return null;
  return repos.find((r) => r.full_name.toLowerCase() === id || slugOf(r.clone_url) === id || slugOf(r.html_url) === id) ?? null;
}

/** All workspaces mapped to one remote repository (several are allowed). */
export function workspacesFor(r: RemoteRepo, ms: MappingSummary[]): MappingSummary[] {
  const k = r.full_name.toLowerCase();
  return ms.filter((m) => { const i = identityOf(m); return i === k || (i !== null && (slugOf(r.clone_url) === i || slugOf(r.html_url) === i)); });
}
