import { sendJson } from './http';

/** A folder's branch, upstream and changed files, as `GET /windows/{window}/git` returns them (`src/services/git.rs`). */
export interface GitStatus {
    branch: string;
    /** The branch it tracks, such as `origin/main`; null for one never pushed. */
    upstream: string | null;
    ahead: number;
    behind: number;
    changes: Change[];
}

export interface Change {
    /** git's two letters: the index, then the working tree; `??` is untracked. */
    code: string;
    path: string;
    /** Where a renamed file came from. */
    from?: string;
    staged: boolean;
    unstaged: boolean;
}

/** Reads a URL that answers with a GitStatus. A failed read rejects with the message the server gave. */
async function readStatus(url: string): Promise<GitStatus> {
    const response = await fetch(url, { headers: { Accept: 'application/json' } });
    if (!response.ok) {
        const body = await response.json().catch(() => null);
        throw new Error(body?.message ?? `The changes could not be read (${response.status}).`);
    }
    return response.json();
}

/** Reads the Git Window's status. */
export function fetchGitStatus(windowId: number): Promise<GitStatus> {
    return readStatus(`/windows/${windowId}/git`);
}

/** Stages the files, or every change when `paths` is left out; answers with the status after. */
export function stage(windowId: number, paths?: string[]): Promise<GitStatus> {
    return sendJson('POST', `/windows/${windowId}/git/staged`, { paths }, 'The files could not be staged');
}

/** Unstages the files, or everything staged when `paths` is left out; answers with the status after. */
export function unstage(windowId: number, paths?: string[]): Promise<GitStatus> {
    return sendJson('DELETE', `/windows/${windowId}/git/staged`, { paths }, 'The files could not be unstaged');
}

/** Commits what is staged; answers with the status after. */
export function commit(windowId: number, message: string): Promise<GitStatus> {
    return sendJson('POST', `/windows/${windowId}/git/commits`, { message }, 'The commit failed');
}

/** Reads a Project's branch and changes, for the status line. */
export function fetchProjectGitStatus(projectId: number): Promise<GitStatus> {
    return readStatus(`/projects/${projectId}/git`);
}

/** The status line's branch chip: the branch, what changed, and how it reads (a detached HEAD is bad, changes warn). */
export function branchSummary(status: Pick<GitStatus, 'branch' | 'changes'>): {
    branch: string;
    detail: string;
    tone: 'ok' | 'warn' | 'bad';
} {
    const changed = status.changes.length;
    const detached = status.branch === 'HEAD (detached)';
    return {
        branch: status.branch,
        detail: changed > 0 ? `${changed} changed` : 'clean',
        tone: detached ? 'bad' : changed > 0 ? 'warn' : 'ok',
    };
}

/** The word for a `git status` code: the index letter, then the working tree; `??` is untracked. */
export function changeLabel(code: string): string {
    if (code === '??') return 'Untracked';
    if (code.includes('D')) return 'Deleted';
    if (code.includes('R')) return 'Renamed';
    if (code.includes('A')) return 'Added';
    if (code.includes('M')) return 'Modified';
    return 'Changed';
}

/** One side of a change: its letter in that list, and the token it is drawn in. Untracked reads U. */
export function sideLetter(change: Change, side: 'staged' | 'unstaged'): { letter: string; tone: string } {
    const raw = side === 'staged' ? change.code[0] : change.code[1];
    const letter = raw === '?' ? 'U' : (raw ?? ' ');
    const tones: Record<string, string> = {
        M: 'text-warning',
        A: 'text-success',
        U: 'text-success',
        D: 'text-destructive',
        R: 'text-violet',
        C: 'text-violet',
    };
    return { letter, tone: tones[letter] ?? 'text-muted-foreground' };
}

/** A path as its folder, ending in `/`, and its file name, so the name can stand out. */
export function splitPath(path: string): { folder: string; name: string } {
    const cut = path.lastIndexOf('/') + 1;
    return { folder: path.slice(0, cut), name: path.slice(cut) };
}
