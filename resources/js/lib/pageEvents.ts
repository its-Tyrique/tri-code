/** A Project's Canvas changed on the server, such as an agent opening a Window (ADR 0004). */
export interface CanvasChanged {
    type: 'canvasChanged';
    /** Absent when the server lost track of what changed: then every Canvas reloads. */
    projectId?: number;
    /** The Window the server is about to close: its Terminal's end is expected. A change follows. */
    closing?: number;
}

/** An agent in a Window wants the user to read `message`; `from` is that Window's title. */
export interface Notice {
    type: 'notice';
    projectId: number;
    windowId: number;
    from: string;
    message: string;
}

/** The server put a Window in front, such as when the user clicked an agent's notification: its Project
 *  is now the open one. */
export interface WindowShown {
    type: 'windowShown';
    projectId: number;
    windowId: number;
}

/** Files were dropped on tri-code's window at `x`, `y` (CSS pixels): a Terminal there types their paths. */
export interface FilesDropped {
    type: 'filesDropped';
    x: number;
    y: number;
    paths: string[];
}

/** The user quit tri-code with unsaved files in an Editor Window: the page asks about each, then quits or cancels. */
export interface QuitRequested {
    type: 'quitRequested';
}

/** What the page hears from the server. */
export type PageEvent = CanvasChanged | Notice | WindowShown | FilesDropped | QuitRequested;

/** The event a socket message carries, or null for one this page doesn't understand. */
export function parsePageEvent(data: unknown): PageEvent | null {
    if (typeof data !== 'string') return null;
    let parsed: unknown;
    try {
        parsed = JSON.parse(data);
    } catch {
        return null;
    }
    if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) return null;
    const event = parsed as Record<string, unknown>;

    if (event.type === 'canvasChanged') {
        return {
            type: 'canvasChanged',
            ...(typeof event.projectId === 'number' ? { projectId: event.projectId } : {}),
            ...(typeof event.closing === 'number' ? { closing: event.closing } : {}),
        };
    }
    if (event.type === 'quitRequested') return { type: 'quitRequested' };
    const { projectId, windowId, from, message, x, y, paths } = event;
    if (
        event.type === 'filesDropped' &&
        typeof x === 'number' &&
        typeof y === 'number' &&
        Array.isArray(paths) &&
        paths.every((path) => typeof path === 'string')
    ) {
        return { type: 'filesDropped', x, y, paths: paths as string[] };
    }
    if (event.type === 'windowShown' && typeof projectId === 'number' && typeof windowId === 'number') {
        return { type: 'windowShown', projectId, windowId };
    }
    if (
        event.type === 'notice' &&
        typeof projectId === 'number' &&
        typeof windowId === 'number' &&
        typeof from === 'string' &&
        typeof message === 'string'
    ) {
        return { type: 'notice', projectId, windowId, from, message };
    }
    return null;
}

/** Whether a Canvas change touches the Canvas showing `openProjectId`. */
export function isFor(change: CanvasChanged, openProjectId: number | null): boolean {
    return change.projectId === undefined || change.projectId === openProjectId;
}

/** How long to wait before reconnecting, after `attempt` tries: 0.5s doubling to 10s. */
export function reconnectDelay(attempt: number): number {
    return Math.min(500 * 2 ** attempt, 10_000);
}

/** Listens for page events until the returned function stops it, reconnecting when the socket drops. */
export function watchPageEvents(onEvent: (event: PageEvent) => void): () => void {
    let socket: WebSocket | undefined;
    let retry: ReturnType<typeof setTimeout> | undefined;
    let attempt = 0;
    let stopped = false;

    const connect = () => {
        socket = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/api/events`);
        socket.onopen = () => (attempt = 0);
        socket.onmessage = (message) => {
            const event = parsePageEvent(message.data);
            if (event) onEvent(event);
        };
        socket.onclose = () => {
            if (stopped) return;
            retry = setTimeout(connect, reconnectDelay(attempt));
            attempt += 1;
        };
    };
    connect();

    return () => {
        stopped = true;
        clearTimeout(retry);
        socket?.close();
    };
}
