import { describe, expect, it } from 'vitest';
import { identityOf, remoteFor, slugOf, workspacesFor } from './identity';

const repo = { id: 1, full_name: 'Me/Template-Made', owner: 'Me', name: 'Template-Made', clone_url: 'https://github.com/Me/Template-Made.git', html_url: 'https://github.com/Me/Template-Made' } as never;
const ws = (path: string, url: string) => ({ id: path, display_name: path, local_path: 'D:\\' + path, remote_full_name: null, remote_url: url }) as never;

describe('remote identity', () => {
  it('parses URL forms', () => {
    expect(slugOf('git@github.com:Me/R.git')).toBe('me/r');
    expect(slugOf('https://github.com/Me/R/')).toBe('me/r');
    expect(slugOf('https://gitlab.com/me/r')).toBeNull();
  });
  it('maps a custom-named folder by its remote, ignoring the folder name', () => {
    const a = ws('my-custom-folder', 'https://github.com/me/template-made.git');
    expect(identityOf(a)).toBe('me/template-made');
    expect(remoteFor(a, [repo])).toBe(repo);
  });
  it('keeps several workspaces for one remote', () => {
    const list = [ws('one', 'https://github.com/Me/Template-Made.git'), ws('two', 'git@github.com:me/template-made.git'), ws('other', 'https://github.com/me/x.git')];
    expect(workspacesFor(repo, list).length).toBe(2);
  });
});
