import type { EditorState } from '@/lib/editorTabs';

/** A folder on one Environment, opened in tri-code. */
export interface Project {
    id: number;
    environmentId: number;
    name: string;
    path: string;
    position: number;
    openedAt: string | null;
    /** Its avatar's colour, and the primary colour while it is open. */
    color: string;
    /** The workspace the Canvas shows, numbered from 0. */
    workspace: number;
    /** The Backdrop behind its Windows: a preset id from `appearance.backdrops`. */
    background: string;
    /** How far the canvas colour covers the Backdrop, 0 to `appearance.percentMax`. */
    dim: number;
    /** How much of the Backdrop shows through the Windows, 0 to `appearance.percentMax`. */
    transparency: number;
    /** Whether the Windows blur what is behind them. */
    frosted: boolean;
    /** Whether the sidebar and bars are transparent too, at the same value. */
    transparentBars: boolean;
    /** The logo file in its folder the sidebar shows, or null for the Auto icon. */
    logo: string | null;
    /** The repo's Project a Worktree is a checkout of; null for a Project of its own. */
    parentId: number | null;
    /** The branch a Worktree was made for; the scan says which it is on now. */
    branch: string | null;
    /** A Folder Copy (ADR 0003) rather than a git worktree. */
    copy: boolean;
    /** The user's name for a Worktree, shown with ◆ in place of its branch. */
    title: string | null;
    /** On a repo's Project: the prefix a new Worktree's branch starts with. */
    branchPrefix: string | null;
    setup: string | null;
    /** On a repo's Project: the ignored files a new Worktree copies, one pattern per line. */
    copyIgnored: string | null;
}

interface WindowBase {
    id: number;
    projectId: number;
    /** Which of its Project's workspaces it is on, numbered from 0. */
    workspace: number;
    /** Tiling order within the Project. */
    position: number;
    label: string | null;
    focusedAt: string | null;
    /** Minimised: off the Canvas since then. */
    minimizedAt: string | null;
    /** Fills the Canvas while it is the focused Window. */
    isMaximized: boolean;
}

/** A Window with its own Terminal, running a Command; `shell` is the login shell. */
export interface TerminalWindow extends WindowBase {
    kind: 'terminal';
    command: string;
}

/** The Project's Git Window: no Terminal and no Command (ADR 0002). */
export interface GitWindow extends WindowBase {
    kind: 'git';
    command: null;
}

/** An Editor Window: the Project's files in a tree, and the file shown. No Terminal and no Command. */
export interface EditorWindow extends WindowBase {
    kind: 'editor';
    command: null;
    /** What it had open, kept across restarts; null when it never opened a file. */
    editorState: EditorState | null;
}

/** One tile on the Canvas; its kind says what it shows. */
export type Window = TerminalWindow | GitWindow | EditorWindow;

/** Where Projects run: Local (no destination), or an ssh destination. */
export interface Environment {
    id: number;
    name: string;
    destination: string | null;
    position: number;
    collapsed: boolean;
    /** Why the last connection test failed; null when it passed or never ran. */
    problem: string | null;
    checkedAt: string | null;
    projects: Project[];
}

/** The app's settings: the Theme and the Canvas's Gap. */
export interface Settings {
    /** `dark` or `light`. */
    theme: string;
    /** The px between Windows on the Canvas, 0 to `appearance.gapMax`. */
    gap: number;
    /** The font for the app's text, or null for the default. */
    interfaceFont: string | null;
    /** The font for the terminals, or null for the default. */
    codeFont: string | null;
    /** Whether the sidebar is a rail of project chips rather than the full list. */
    sidebarCollapsed: boolean;
}

/** What a new Window can run, as the New Window menu offers it. */
export interface Command {
    id: string;
    name: string;
    /** A lucide icon name, as `@lucide/svelte` exports it. */
    icon: string;
}

/** One of a fixed set of options: the id the server stores, and its name in the UI. */
export interface Choice {
    id: string;
    name: string;
}

/** What the appearance controls offer, and the limits the server holds them to: a shared prop on every page. */
export interface Appearance {
    /** The Project colours, in the order the server gives them out. */
    projectColors: string[];
    backdrops: Choice[];
    themes: Choice[];
    /** The largest gap between Windows, in px. */
    gapMax: number;
    /** The most a Project's Dim and Transparency go to, in percent. */
    percentMax: number;
}
