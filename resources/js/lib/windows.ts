import { router } from '@inertiajs/svelte';
import { mayCloseWindow } from '@/lib/unsavedFiles';
import { markClosing, unmarkClosing } from '@/lib/closing';

// The server owns the Canvas: each change is a visit, and the page keeps its Terminals across it.
const visit = { preserveScroll: true, preserveState: true };

/** Opens a Window running the Command (the login shell without one) on the Project's active workspace, focused. */
export function openWindow(projectId: number, command?: string) {
    router.post(`/projects/${projectId}/windows`, command === undefined ? {} : { command }, visit);
}

export function focusWindow(windowId: number) {
    router.patch(`/windows/${windowId}`, { focused: true }, visit);
}

/** Sends the Window to another of its Project's workspaces (0 to 3), focused there. */
export function sendWindow(windowId: number, workspace: number) {
    router.patch(`/windows/${windowId}`, { workspace }, visit);
}

/** Shows another of the Project's workspaces (0 to 3) on the Canvas. */
export function goToWorkspace(projectId: number, workspace: number) {
    router.patch(`/projects/${projectId}`, { workspace }, visit);
}

/** Opens the Project's Git Window, or focuses the one it has. */
export function openGitWindow(projectId: number) {
    router.post(`/projects/${projectId}/windows`, { kind: 'git' }, visit);
}

/** Opens a new Editor Window on the Project's active workspace, focused. */
export function openEditorWindow(projectId: number) {
    router.post(`/projects/${projectId}/windows`, { kind: 'editor' }, visit);
}

/** Takes the Window off the Canvas; focusing it brings it back. */
export function minimizeWindow(windowId: number) {
    router.patch(`/windows/${windowId}`, { minimized: true }, visit);
}

/** Maximises the Window, or tiles it again. */
export function maximizeWindow(windowId: number, isMaximized: boolean) {
    router.patch(`/windows/${windowId}`, { maximized: isMaximized }, visit);
}

/**
 * Closes the Window, ending its Terminal. Its Terminal then says nothing: the Window is simply gone.
 * An Editor Window with unsaved files asks about them first, and stays when the user cancels.
 */
export async function closeWindow(windowId: number) {
    if (!(await mayCloseWindow(windowId))) return;
    markClosing(windowId);
    router.delete(`/windows/${windowId}`, {
        ...visit,
        onError: () => unmarkClosing(windowId),
    });
}
