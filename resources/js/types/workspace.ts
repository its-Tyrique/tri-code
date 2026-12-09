/** A folder on one Environment, opened in tri-code. */
export interface Project {
    id: number;
    environmentId: number;
    name: string;
    path: string;
    position: number;
    openedAt: string | null;
}

/** Where Projects run: Local (no destination), or an ssh destination. */
export interface Environment {
    id: number;
    name: string;
    destination: string | null;
    position: number;
    collapsed: boolean;
    projects: Project[];
}
