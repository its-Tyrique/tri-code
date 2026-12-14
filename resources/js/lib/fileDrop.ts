// Files dropped on a Terminal type their paths into it, as in other terminals: how an agent is handed
// a PDF or a screenshot (main's 2335500). The desktop binary hears the drop and tells the page where
// it landed (PageEvent `filesDropped`); the Terminal there types the paths through its own input.

/** A path as typed at a POSIX prompt: bare when nothing in it is special to a shell, else single-quoted. */
export function quotePath(path: string): string {
    return /^[\w@%+=:,./-]+$/.test(path) ? path : `'${path.replace(/'/g, `'\\''`)}'`;
}

/** What a drop types: the quoted paths, a space apart, with a space after so typing can go on. */
export function droppedText(paths: string[]): string {
    return paths.map(quotePath).join(' ') + ' ';
}

const typers = new Map<number, (text: string) => void>();

/** A Terminal's input, by its Window, while it is open; the returned function forgets it. */
export function registerTerminal(windowId: number, type: (text: string) => void): () => void {
    typers.set(windowId, type);
    return () => {
        if (typers.get(windowId) === type) typers.delete(windowId);
    };
}

/** Types `text` into the Terminal of the Window under the point, answering that Window, or null. */
export function typeAt(x: number, y: number, text: string): number | null {
    const frame = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-window-id]');
    const windowId = Number(frame?.dataset.windowId);
    const type = typers.get(windowId);
    if (!type) return null;
    type(text);
    return windowId;
}
