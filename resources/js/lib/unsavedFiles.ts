import { sendJson } from '@/lib/http';

/** What an Editor Window gives the page so its unsaved files aren't lost by closing it or quitting. */
export interface UnsavedGuard {
    hasUnsavedFiles(): boolean;
    /** Asks "Save changes to <name>?" about each unsaved file: true to go ahead, false when cancelled. */
    settle(): Promise<boolean>;
}

const guards = new Map<number, UnsavedGuard>();
let reported = false;

/** Guards a Window's unsaved files until the returned function is called, as the Window goes. */
export function guardWindow(windowId: number, guard: UnsavedGuard): () => void {
    guards.set(windowId, guard);
    return () => {
        if (guards.get(windowId) === guard) guards.delete(windowId);
        reportUnsavedFiles();
    };
}

/** Whether the Window may close: asks about its unsaved files first, if it has any. */
export async function mayCloseWindow(windowId: number): Promise<boolean> {
    const guard = guards.get(windowId);
    return !guard?.hasUnsavedFiles() || guard.settle();
}

/** Whether tri-code may quit: asks about every Window's unsaved files in turn, stopping at a Cancel. */
export async function mayQuit(): Promise<boolean> {
    for (const guard of guards.values()) {
        if (guard.hasUnsavedFiles() && !(await guard.settle())) return false;
    }
    return true;
}

/** Tells the server whether quitting must ask first, when that changed. */
export function reportUnsavedFiles(send = sendUnsaved) {
    const hasUnsavedFiles = [...guards.values()].some((guard) => guard.hasUnsavedFiles());
    if (hasUnsavedFiles === reported) return;
    reported = hasUnsavedFiles;
    send(hasUnsavedFiles);
}

function sendUnsaved(hasUnsavedFiles: boolean) {
    sendJson('PUT', '/unsaved-files', { hasUnsavedFiles }, "Couldn't keep track of unsaved files").catch(() => {
        reported = !hasUnsavedFiles;
    });
}

/** Answers the server's question once the user has: quit, or stay. */
export async function answerQuit() {
    const method = (await mayQuit()) ? 'POST' : 'DELETE';
    await sendJson(method, '/quit', undefined, "Couldn't quit").catch(() => {});
}
