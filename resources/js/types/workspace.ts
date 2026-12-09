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
