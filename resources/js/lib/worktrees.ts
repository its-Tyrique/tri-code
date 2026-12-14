import { getJson, sendJson } from './http';
import type { Project } from '@/types/workspace';

/** What git says of one Worktree row (`src/services/worktrees.rs`). */
export interface WorktreeState {
    projectId: number;
    /** The branch it is on now; null on a detached HEAD or when its folder is gone. */
    branch: string | null;
    missing: boolean;
    /** A Folder Copy whose nested repos are on different branches: its label carries ≠. */
    isMixed: boolean;
}

/** A repo's checkouts, as `POST /projects/{project}/worktree-scans` answers. */
export interface Scan {
    /** The branch the repo's own folder is on; null when it isn't a repo. */
    branch: string | null;
    worktrees: WorktreeState[];
    /** How many checkouts were new and became rows: the page reloads its Projects when any were. */
    adopted: number;
}

/** Reads the repo's checkouts; new ones in `<repo>.worktrees/` become Worktree rows. */
export function scanWorktrees(projectId: number): Promise<Scan> {
    return sendJson('POST', `/projects/${projectId}/worktree-scans`, {}, 'The worktrees could not be read');
}

/** The Worktrees of `repo`, in their order. */
export function worktreesOf(repo: Project, projects: Project[]): Project[] {
    return projects.filter((project) => project.parentId === repo.id);
}

/**
 * The Project whose look a Project wears: a Worktree takes its repo's icon, colour and Backdrop;
 * its windows and workspaces stay its own.
 */
export function lookOf(project: Project, projects: Project[]): Project {
    if (project.parentId === null) return project;
    return projects.find((candidate) => candidate.id === project.parentId) ?? project;
}

/** `branch` less the repo's prefix, as the folder and the label show it. */
export function unprefixed(branch: string, prefix: string | null): string {
    const clean = prefix?.trim() ?? '';
    return clean !== '' && branch.startsWith(clean) && branch.length > clean.length
        ? branch.slice(clean.length)
        : branch;
}

/** What a Worktree's row is called, and whether that is a name the user gave it (shown with ◆). */
export interface Label {
    text: string;
    isNamed: boolean;
    /** The whole branch and folder, for the row's tooltip. */
    tip: string;
}

/**
 * The label rule (GLOSSARY.md, Worktree): the user's title; else the branch it is on, less the repo's
 * prefix (with ≠ for a Folder Copy whose repos are on different branches); else its folder's name.
 */
export function labelOf(worktree: Project, repo: Project | undefined, state: WorktreeState | undefined): Label {
    const folder = worktree.path.split('/').filter(Boolean).pop() ?? worktree.path;
    const branch = state?.branch ?? worktree.branch;
    const tip = [branch, folder].filter(Boolean).join(' · ');
    if (worktree.title) return { text: worktree.title, isNamed: true, tip };
    const mixed = state?.isMixed ? ' ≠' : '';
    if (branch) return { text: unprefixed(branch, repo?.branchPrefix ?? null) + mixed, isNamed: false, tip };
    return { text: folder, isNamed: false, tip };
}

/** A Worktree's tile on the collapsed rail: the first letters of the label's last part. */
export function tileLabel(label: Label): string {
    return label.text.split('/').pop()?.slice(0, 2) || '?';
}

/** An ignored file New worktree offers to copy into the new checkout. */
export interface IgnoredFile {
    path: string;
    size: number;
}

/** What New worktree starts from, as `GET /projects/{project}/worktree-form` answers. */
export interface WorktreeForm {
    branchPrefix: string | null;
    setup: string | null;
    /** The ignored files ticked last time. */
    copyIgnored: string[];
    ignored: IgnoredFile[];
    branches: string[];
    /** Not a repo: the folder is copied, and these nested repos are checked out on the branch. */
    copiedRepos: string[] | null;
}

export function fetchWorktreeForm(repoId: number): Promise<WorktreeForm> {
    return getJson(`/projects/${repoId}/worktree-form`, 'The repo could not be read.');
}

/** The files to tick at first: last time's ticks that are still there, else every env file. */
export function initialTicks(form: WorktreeForm): Set<string> {
    const paths = form.ignored.map((file) => file.path);
    const kept = form.copyIgnored.filter((path) => paths.includes(path));
    if (form.copyIgnored.length > 0) return new Set(kept);
    return new Set(paths.filter((path) => /(^|\/)\.env[^/]*$/.test(path)));
}

/** The whole branch name: the prefix before what was typed, unless it is typed already. */
export function fullBranch(typed: string, prefix: string): string {
    const name = typed.trim();
    if (name === '' || prefix === '' || name.startsWith(prefix)) return name;
    return `${prefix}${name}`;
}

/** A file size as the dialog shows it: B, KB or MB. */
export function sizeLabel(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
    return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

/** What finishing a Worktree would do, as `GET /projects/{worktree}/finish` answers. */
export interface FinishPreview {
    branch: string | null;
    /** What finishing would throw away, by path. */
    uncommitted: string[];
    /** The checkout's folder is gone already: finishing only forgets it. */
    isMissing: boolean;
    /** A Folder Copy's: what goes back to the folder, and the files changed on both sides. */
    changes: CopyChanges | null;
}

/** What finishing a Folder Copy carries back (`folder_copies::Changes`). */
export interface CopyChanges {
    changed: string[];
    deleted: string[];
    conflicts: string[];
}

export interface Finished {
    branch: string | null;
    /** Deleted because it was merged; an unmerged branch is kept. */
    isBranchDeleted: boolean;
}

export function fetchFinishPreview(worktreeId: number): Promise<FinishPreview> {
    return getJson(`/projects/${worktreeId}/finish`, 'The worktree could not be read.');
}

/** `copyWins`: a Folder Copy's conflicting files whose copy wins; the folder's wins for the rest. */
export function finishWorktree(worktreeId: number, discard: boolean, copyWins: string[] = []): Promise<Finished> {
    return sendJson(
        'POST',
        `/projects/${worktreeId}/finish`,
        { discard, copyWins },
        'The worktree could not be finished.',
    );
}

/** What the dialog says happened to the branch once the Worktree is finished. */
export function finishedMessage(finished: Finished): string | null {
    if (finished.branch === null) return null;
    return finished.isBranchDeleted
        ? `Deleted ${finished.branch}: it was merged.`
        : `Kept ${finished.branch}: it isn't merged yet.`;
}
