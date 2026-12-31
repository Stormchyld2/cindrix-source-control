import type { ApiError } from './host/types';

export interface Friendly { title: string; hint?: string; screen?: string }

/** Turn a typed service error into actionable text. Never shows raw stack traces. */
export function friendly(e: unknown): Friendly {
  const err = (e && typeof e === 'object' && 'kind' in e ? e : { kind: 'internal', message: String(e) }) as ApiError;
  switch (err.kind) {
    case 'program_not_found': return { title: 'A required program is missing', hint: `${err.message} Open Environment to see what to install; nothing is installed without your confirmation.`, screen: 'environment' };
    case 'shell_not_found': return { title: 'That shell is not available', hint: `${err.message} Choose another shell, or open Environment to check your tools.`, screen: 'environment' };
    case 'git_missing': return { title: 'Git is not installed', hint: 'Install Git for Windows, then choose Refresh in Settings > Git.', screen: 'settings' };
    case 'identity_missing': return { title: 'Git needs your name and email before it can commit', hint: 'Enter them in Settings > Git, then commit again.', screen: 'settings' };
    case 'nothing_staged': return { title: 'Nothing is staged', hint: 'Tick the files you want to include, then commit.' };
    case 'hook_failed': return { title: 'A Git hook rejected the commit', hint: err.message };
    case 'auth_failed': return { title: 'GitHub did not accept the credentials', hint: 'Reconnect in Settings > GitHub. API sign-in and Git transport are checked separately there.', screen: 'settings' };
    case 'unauthorized': return { title: 'Your GitHub token expired or was revoked', hint: 'Reconnect in Settings > GitHub with a new token.', screen: 'settings' };
    case 'rate_limited': return { title: 'GitHub rate limit reached', hint: 'Wait for the limit to reset (see Settings > GitHub) and try again.' };
    case 'offline': return { title: 'You appear to be offline', hint: 'GitHub could not be reached by name. Local work is unaffected and nothing was lost. Try again when your connection is back.' };
    case 'network': return { title: 'The network connection to GitHub failed', hint: 'The connection was refused, timed out or was interrupted (a proxy, firewall or VPN can cause this). Local work is unaffected.' };
    case 'insufficient_permissions': return { title: 'Your token is not allowed to do this', hint: 'GitHub accepted your sign-in but refused the action. For a fine-grained token, set Contents to "Read and write" (and include this repository); for a classic token, tick "repo". Then reconnect in Settings > GitHub.', screen: 'settings' };
    case 'repo_access': return { title: 'This repository is not accessible with your credentials', hint: 'GitHub reports it as not found for this token. Private repositories need the token to include them; organization repositories may need SSO authorization of the token. Check the repository name and token access.', screen: 'settings' };
    case 'branch_protected': return { title: 'The branch is protected on GitHub', hint: 'The branch rules do not allow a direct push. Push to a different branch and open a pull request, or ask a repository admin. Your local commit is safe.' };
    case 'remote_rejected': return { title: 'GitHub rejected the update', hint: err.message };
    case 'push_rejected': return { title: 'Push rejected: the remote has newer work (non-fast-forward)', hint: 'Fetch, then Pull to integrate it, then push again. Force push is not offered.' };
    case 'dirty_working_tree': return { title: 'Local changes would be overwritten', hint: 'Commit or discard the affected changes first. Nothing was changed.' };
    case 'conflicts': return { title: 'Stopped with conflicts', hint: 'Resolve the conflicted files, then continue — or abort to return to where you were.', screen: 'branches' };
    case 'destination_not_empty': return { title: 'That folder is not empty', hint: 'Choose an empty folder. Existing files are never overwritten.' };
    case 'not_a_repository': return { title: 'That folder is not a Git repository', hint: 'Use Connect Local Folder > Initialize to create one.' };
    case 'folder_missing': return { title: 'The repository folder is missing', hint: err.message };
    case 'remote_exists': return { title: 'A remote with that name already points elsewhere', hint: 'It was not changed. Edit the remote URL explicitly if you intend to repoint it.' };
    case 'cancelled': return { title: 'Cancelled', hint: 'No changes were made by the cancelled step.' };
    case 'timeout': return { title: 'The operation timed out', hint: 'Check your connection and try again.' };
    case 'no_github_remote': return { title: 'No GitHub remote', hint: 'This repository has no GitHub origin. Link one from Repositories.' };
    case 'not_connected': return { title: 'GitHub is not connected', hint: 'Connect in Settings > GitHub. Local Git features keep working.', screen: 'settings' };
    case 'forbidden': return { title: 'GitHub denied this action', hint: err.message };
    case 'confirmation_required': return { title: 'Confirmation required', hint: err.message };
    default: return { title: err.message || 'Something went wrong' };
  }
}

export function errKind(e: unknown): string { return (e && typeof e === 'object' && 'kind' in e ? (e as ApiError).kind : 'internal'); }
