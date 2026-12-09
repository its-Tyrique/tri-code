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
}

/** One tile on the Canvas, with its own Terminal. */
export interface Window {
    id: number;
    projectId: number;
    /** Which of its Project's four workspaces it is on, 0 to 3. */
    workspace: number;
    /** Tiling order within the Project. */
    position: number;
    /** The Command its Terminal runs; `shell` is the login shell. */
    command: string;
    label: string | null;
    focusedAt: string | null;
}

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

/** What a new Window can run, as the New Window menu offers it. */
export interface Command {
    id: string;
    name: string;
    /** A lucide icon name, as `@lucide/svelte` exports it. */
    icon: string;
}
