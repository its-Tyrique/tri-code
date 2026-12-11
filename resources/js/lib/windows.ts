import { router } from '@inertiajs/svelte';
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

/** Closes the Window, ending its Terminal. Its Terminal then says nothing: the Window is simply gone. */
export function closeWindow(windowId: number) {
    markClosing(windowId);
    router.delete(`/windows/${windowId}`, {
        ...visit,
        onError: () => unmarkClosing(windowId),
    });
}
