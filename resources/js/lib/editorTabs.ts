import { sendJson } from '@/lib/http';

/** What an Editor Window has open, as the server keeps it across restarts. Paths are relative to the Project's folder. */
export interface EditorState {
    /** The open files, in tab order. */
    openPaths: string[];
    /** The file shown, one of `openPaths`. */
    activePath: string | null;
    /** The file in the Preview Tab, which the next single click replaces. */
    previewPath: string | null;
    /** The tree's open folders. */
    expandedFolders: string[];
}

/** The tabs alone: `EditorState` without the tree. */
export type Tabs = Pick<EditorState, 'openPaths' | 'activePath' | 'previewPath'>;

export const noTabs: Tabs = { openPaths: [], activePath: null, previewPath: null };

/**
 * Opens `path`. A single click (`keep` false) shows it in the Preview Tab, replacing the file that
 * was there; a double-click (`keep` true) keeps it in a tab of its own. A file already open is shown,
 * and kept when asked. A new tab goes after the one shown.
 */
export function openTab(tabs: Tabs, path: string, keep: boolean): Tabs {
    if (tabs.openPaths.includes(path)) {
        const previewPath = keep && tabs.previewPath === path ? null : tabs.previewPath;
        return { ...tabs, activePath: path, previewPath };
    }

    const preview = tabs.previewPath;
    const openPaths =
        preview !== null
            ? tabs.openPaths.map((open) => (open === preview ? path : open))
            : insertAfter(tabs.openPaths, tabs.activePath, path);
    return { openPaths, activePath: path, previewPath: keep ? null : path };
}

/** Keeps the Preview Tab's file in a tab of its own, as a double-click on it does. */
export function keepTab(tabs: Tabs, path: string): Tabs {
    return tabs.previewPath === path ? { ...tabs, previewPath: null } : tabs;
}

/** Closes `path`'s tab. When it was shown, the tab after it is shown, else the one before. */
export function closeTab(tabs: Tabs, path: string): Tabs {
    const index = tabs.openPaths.indexOf(path);
    if (index === -1) return tabs;

    const openPaths = tabs.openPaths.filter((open) => open !== path);
    const activePath = tabs.activePath === path ? (openPaths[index] ?? openPaths[index - 1] ?? null) : tabs.activePath;
    return { openPaths, activePath, previewPath: tabs.previewPath === path ? null : tabs.previewPath };
}

function insertAfter(paths: string[], after: string | null, path: string): string[] {
    const index = after === null ? -1 : paths.indexOf(after);
    return index === -1 ? [...paths, path] : [...paths.slice(0, index + 1), path, ...paths.slice(index + 1)];
}

/** Keeps the Window's state on the server, so a restart brings its tabs and tree back. */
export function saveEditorState(windowId: number, state: EditorState): Promise<EditorState> {
    return sendJson('PUT', `/windows/${windowId}/editor-state`, state, "Couldn't keep the open files");
}
