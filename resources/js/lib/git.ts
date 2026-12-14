import { getJson, sendJson } from './http';

/** A folder's branch, upstream and changed files, as `GET /windows/{window}/git` returns them (`src/services/git.rs`). */
export interface GitStatus {
    branch: string;
    /** The branch it tracks, such as `origin/main`; null for one never pushed. */
    upstream: string | null;
    ahead: number;
    behind: number;
    changes: Change[];
    /** A rebase or merge a pull stopped on a conflict, waiting for Continue or Abort. */
    operation: 'rebase' | 'merge' | null;
}

export interface Change {
    /** git's two letters: the index, then the working tree; `??` is untracked. */
    code: string;
    path: string;
    /** Where a renamed file came from. */
    from?: string;
    staged: boolean;
    unstaged: boolean;
    /** Stopped on a conflict: in neither list until it is resolved and staged. */
    conflicted: boolean;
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

/** A remote the branch can be pushed to. */
export interface Remote {
    name: string;
    url: string;
}

/** The remotes, and how many commits on HEAD no remote has yet. */
export async function fetchRemotes(windowId: number): Promise<{ remotes: Remote[]; unpushed: number }> {
    const response = await fetch(`/windows/${windowId}/git/remotes`, { headers: { Accept: 'application/json' } });
    if (!response.ok) {
        const body = await response.json().catch(() => null);
        throw new Error(body?.message ?? `The remotes could not be read (${response.status}).`);
    }
    return response.json();
}

/** Pushes to the upstream, or to `remote`, which becomes the upstream; answers with the status after. */
export function push(windowId: number, remote?: string): Promise<GitStatus> {
    return sendJson('POST', `/windows/${windowId}/git/pushes`, { remote }, 'The push failed');
}

export type PullMode = 'rebase' | 'merge' | 'fast_forward_only';

export interface PullOptions {
    mode: PullMode;
    autostash: boolean;
}

/** Pulls the upstream in; a conflict rejects with git's message and leaves the operation stopped. */
export function pull(windowId: number, options: PullOptions): Promise<GitStatus> {
    return sendJson('POST', `/windows/${windowId}/git/pulls`, options, 'The pull failed');
}

/** Fetches from the remote so the count to pull is current; answers with the status after. */
export function fetchUpstream(windowId: number): Promise<GitStatus> {
    return sendJson('POST', `/windows/${windowId}/git/fetches`, {}, 'The fetch failed');
}

/** Continues the stopped rebase or merge. */
export function continueOperation(windowId: number): Promise<GitStatus> {
    return sendJson('PATCH', `/windows/${windowId}/git/operation`, {}, 'It could not continue');
}

/** Aborts the stopped rebase or merge. */
export function abortOperation(windowId: number): Promise<GitStatus> {
    return sendJson('DELETE', `/windows/${windowId}/git/operation`, {}, 'It could not abort');
}

const pullKey = 'tri-code.pullOptions';

/** How Pull pulls, kept on this machine: rebase with autostash to start. */
export function savedPullOptions(): PullOptions {
    try {
        const saved = JSON.parse(localStorage.getItem(pullKey) ?? '{}');
        const modes: PullMode[] = ['rebase', 'merge', 'fast_forward_only'];
        return {
            mode: modes.includes(saved.mode) ? saved.mode : 'rebase',
            autostash: saved.autostash !== false,
        };
    } catch {
        return { mode: 'rebase', autostash: true };
    }
}

export function savePullOptions(options: PullOptions) {
    localStorage.setItem(pullKey, JSON.stringify(options));
}

/** Branches a pull request usually goes into, never out of: the PR step isn't lit on them. */
const trunks = ['main', 'master'];

/**
 * The step the flow lights next: pull what came in first, then push what is here, then open the
 * pull request. `pullRequest` is undefined until it has been read.
 */
export function nextStep(status: GitStatus, pullRequest?: PullRequest | null): 'pull' | 'push' | 'pr' | 'merge' | null {
    if (status.operation) return null;
    if (status.behind > 0) return 'pull';
    if (status.ahead > 0 || (status.upstream === null && status.branch !== 'HEAD (detached)')) return 'push';
    if (pullRequest?.state === 'open') return isReadyToMerge(pullRequest) ? 'merge' : null;
    if (pullRequest !== undefined && status.upstream && !trunks.includes(status.branch)) return 'pr';
    return null;
}

/** An open pull request that isn't a draft, has no conflicts, and whose checks all passed or were skipped. */
export function isReadyToMerge(pullRequest: PullRequest): boolean {
    return (
        pullRequest.state === 'open' &&
        !pullRequest.isDraft &&
        pullRequest.mergeable !== 'conflicting' &&
        pullRequest.checks.every((check) => check.outcome === 'passed' || check.outcome === 'skipped')
    );
}

/** The branch's pull request, as `GET /windows/{window}/git/pull-request` gives it (`src/services/github.rs`). */
export interface PullRequest {
    number: number;
    title: string;
    state: 'open' | 'merged' | 'closed';
    url: string;
    isDraft: boolean;
    base: string;
    mergeable: 'mergeable' | 'conflicting' | 'unknown';
    checks: CheckRun[];
}

export interface CheckRun {
    name: string;
    outcome: 'pending' | 'passed' | 'failed' | 'skipped';
}

/** What the Open a pull request drawer starts from. */
export interface PullRequestForm {
    /** gh's default repo, `owner/repo`; null until one is picked from `repos`. */
    repo: string | null;
    repos: string[];
    title: string;
    base: string | null;
}

export type MergeMethod = 'merge' | 'squash' | 'rebase';

/** The branch's pull request, and how its Project merged the last one. */
export interface PullRequestAnswer {
    pullRequest: PullRequest | null;
    mergeMethod: MergeMethod;
}

export interface NewPullRequest {
    title: string;
    body: string;
    base: string;
    draft: boolean;
}

/** The branch's pull request, open or the last one (null when it never had one). */
export function fetchPullRequest(windowId: number): Promise<PullRequestAnswer> {
    return getJson(`/windows/${windowId}/git/pull-request`, 'The pull request could not be read');
}

export function fetchPullRequestForm(windowId: number): Promise<PullRequestForm> {
    return getJson(`/windows/${windowId}/git/pull-request/form`, 'gh could not be read');
}

/** Makes `repo` gh's default for this folder; answers with the form after. */
export function chooseRepo(windowId: number, repo: string): Promise<PullRequestForm> {
    return sendJson('PUT', `/windows/${windowId}/git/pull-request/form`, { repo }, 'The repo could not be saved');
}

/** Opens the branch's pull request; answers with it. */
export function createPullRequest(windowId: number, input: NewPullRequest): Promise<PullRequestAnswer> {
    return sendJson('POST', `/windows/${windowId}/git/pull-request`, input, 'The pull request could not be opened');
}

/** Merges the open pull request; the Project remembers `method`. Answers with it merged. */
export function mergePullRequest(
    windowId: number,
    input: { method: MergeMethod; deleteBranch: boolean },
): Promise<PullRequestAnswer> {
    return sendJson('POST', `/windows/${windowId}/git/pull-request/merges`, input, 'The merge failed');
}

/** Opens the pull request in the browser. */
export async function openPullRequest(windowId: number): Promise<void> {
    await sendJson('POST', `/windows/${windowId}/git/pull-request/opening`, {}, 'The browser did not open');
}

/** Whether a check is still running, so the pull request is worth reading again soon. */
export function isChecking(pullRequest: PullRequest | null | undefined): boolean {
    return pullRequest?.state === 'open' && pullRequest.checks.some((check) => check.outcome === 'pending');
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
