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

/** What Undo sends back to put a discarded file as it was; `blob` is null when there was no file to save. */
export interface Saved {
    path: string;
    blob: string | null;
}

/** Discards a file's changes; answers with the status after and what Undo needs. */
export function discard(windowId: number, path: string): Promise<{ status: GitStatus; saved: Saved }> {
    return sendJson('POST', `/windows/${windowId}/git/discards`, { path }, 'The changes could not be discarded');
}

/** Puts a discarded file back; answers with the status after. */
export function undoDiscard(windowId: number, saved: Saved): Promise<GitStatus> {
    return sendJson('DELETE', `/windows/${windowId}/git/discards`, saved, 'The file could not be put back');
}

/** Which side of a file a diff shows; an untracked file is all new. */
export type DiffSide = 'staged' | 'unstaged' | 'untracked';

/** One file's diff, parsed on the server (`FileDiff` in `src/services/git.rs`). */
export interface FileDiff {
    binary: boolean;
    hunks: Hunk[];
    added: number;
    removed: number;
    /** The diff's lines in all, when only the first 5,000 came. */
    cutOffAt: number | null;
}

export interface Hunk {
    header: string;
    lines: DiffLine[];
}

export interface DiffLine {
    kind: 'context' | 'added' | 'removed';
    old: number | null;
    new: number | null;
    text: string;
}

/** The side to diff for a change in a list: the Changes list's untracked file is all new. */
export function diffSide(change: Change, list: 'staged' | 'unstaged'): DiffSide {
    if (list === 'staged') return 'staged';
    return change.code === '??' ? 'untracked' : 'unstaged';
}

/** Reads one file's diff. */
export async function fetchDiff(windowId: number, change: Change, side: DiffSide): Promise<FileDiff> {
    const query = new URLSearchParams({ path: change.path, side });
    if (side === 'staged' && change.from) query.set('from', change.from);
    const response = await fetch(`/windows/${windowId}/git/diff?${query}`, { headers: { Accept: 'application/json' } });
    if (!response.ok) {
        const body = await response.json().catch(() => null);
        throw new Error(body?.message ?? `The diff could not be read (${response.status}).`);
    }
    return response.json();
}

/** A row of a Split diff: the line before on the left, after on the right; null leaves a gap. */
export interface SplitRow {
    left: DiffLine | null;
    right: DiffLine | null;
}

/** Lays a hunk out side by side: context on both sides, each run of removed lines beside the added ones that follow it. */
export function splitRows(lines: DiffLine[]): SplitRow[] {
    const rows: SplitRow[] = [];
    let removed: DiffLine[] = [];
    let added: DiffLine[] = [];
    const flush = () => {
        for (let i = 0; i < Math.max(removed.length, added.length); i++) {
            rows.push({ left: removed[i] ?? null, right: added[i] ?? null });
        }
        removed = [];
        added = [];
    };

    for (const line of lines) {
        if (line.kind === 'removed') {
            if (added.length > 0) flush();
            removed.push(line);
        } else if (line.kind === 'added') {
            added.push(line);
        } else {
            flush();
            rows.push({ left: line, right: line });
        }
    }
    flush();
    return rows;
}

export type DiffLayout = 'unified' | 'split';

const layoutKey = 'tri-code.diffLayout';

/** The Unified or Split choice, kept on this machine. */
export function savedDiffLayout(): DiffLayout {
    return localStorage.getItem(layoutKey) === 'split' ? 'split' : 'unified';
}

export function saveDiffLayout(layout: DiffLayout) {
    localStorage.setItem(layoutKey, layout);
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
