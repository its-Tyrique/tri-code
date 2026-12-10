/** A folder's branch and changed files, as `GET /windows/{window}/git` returns them (`src/services/git.rs`). */
export interface GitStatus {
    branch: string;
    changes: { code: string; path: string }[];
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

/** Reads a Project's branch and changes, for the status line. */
export function fetchProjectGitStatus(projectId: number): Promise<GitStatus> {
    return readStatus(`/projects/${projectId}/git`);
}

/** The status line's branch chip: the branch, what changed, and how it reads (a detached HEAD is bad, changes warn). */
export function branchSummary(status: GitStatus): { branch: string; detail: string; tone: 'ok' | 'warn' | 'bad' } {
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
