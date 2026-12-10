/** A folder's branch and changed files, as `GET /windows/{window}/git` returns them (`src/services/git.rs`). */
export interface GitStatus {
    branch: string;
    changes: { code: string; path: string }[];
}

/** Reads the Git Window's status. A failed read rejects with the message the server gave. */
export async function fetchGitStatus(windowId: number): Promise<GitStatus> {
    const response = await fetch(`/windows/${windowId}/git`, { headers: { Accept: 'application/json' } });
    if (!response.ok) {
        const body = await response.json().catch(() => null);
        throw new Error(body?.message ?? `The changes could not be read (${response.status}).`);
    }
    return response.json();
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
