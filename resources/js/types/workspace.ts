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
    /** The workspace the Canvas shows, 0 to 3. */
    workspace: number;
    /** The Backdrop behind its Windows: a preset id from `BACKDROPS`. */
    background: string;
    /** How far the canvas colour covers the Backdrop, 0 to 85 percent. */
    dim: number;
    /** How much of the Backdrop shows through the Windows, 0 to 85 percent. */
    transparency: number;
    /** Whether the Windows blur what is behind them. */
    frosted: boolean;
    /** Whether the sidebar and bars are transparent too, at the same value. */
    transparentBars: boolean;
}

interface WindowBase {
    id: number;
    projectId: number;
    /** Which of its Project's four workspaces it is on, 0 to 3. */
    workspace: number;
    /** Tiling order within the Project. */
    position: number;
    label: string | null;
    focusedAt: string | null;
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

/** One tile on the Canvas; its kind says what it shows. */
export type Window = TerminalWindow | GitWindow;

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
    /** The px between Windows on the Canvas, 0 to 64. */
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
