import { sendJson } from './http';
import type { Project } from '@/types/workspace';

/** What git says of one Worktree row (`src/services/worktrees.rs`). */
export interface WorktreeState {
    projectId: number;
    /** The branch it is on now; null on a detached HEAD or when its folder is gone. */
    branch: string | null;
    missing: boolean;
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
 * prefix; else its folder's name.
 */
export function labelOf(worktree: Project, repo: Project | undefined, state: WorktreeState | undefined): Label {
    const folder = worktree.path.split('/').filter(Boolean).pop() ?? worktree.path;
    const branch = state?.branch ?? worktree.branch;
    const tip = [branch, folder].filter(Boolean).join(' · ');
    if (worktree.title) return { text: worktree.title, isNamed: true, tip };
    if (branch) return { text: unprefixed(branch, repo?.branchPrefix ?? null), isNamed: false, tip };
    return { text: folder, isNamed: false, tip };
}

/** A Worktree's tile on the collapsed rail: the first letters of the label's last part. */
export function tileLabel(label: Label): string {
    return label.text.split('/').pop()?.slice(0, 2) || '?';
}
