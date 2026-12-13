/** A change to a Project's Canvas, made on the server, such as an agent opening a Window (ADR 0004). */
export interface CanvasChange {
    /** Absent when the server lost track of what changed: then every Canvas reloads. */
    projectId?: number;
    /** The Window the server is about to close: its Terminal's end is expected. A change follows. */
    closing?: number;
}

/** The change a socket message carries, or null for one this page doesn't understand. */
export function parseCanvasChange(data: unknown): CanvasChange | null {
    if (typeof data !== 'string') return null;
    let parsed: unknown;
    try {
        parsed = JSON.parse(data);
    } catch {
        return null;
    }
    if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) return null;

    const { projectId, closing } = parsed as Record<string, unknown>;
    return {
        ...(typeof projectId === 'number' ? { projectId } : {}),
        ...(typeof closing === 'number' ? { closing } : {}),
    };
}

/** Whether a change touches the Canvas showing `openProjectId`. */
export function isFor(change: CanvasChange, openProjectId: number | null): boolean {
    return change.projectId === undefined || change.projectId === openProjectId;
}

/** How long to wait before reconnecting, after `attempt` tries: 0.5s doubling to 10s. */
export function reconnectDelay(attempt: number): number {
    return Math.min(500 * 2 ** attempt, 10_000);
}

/** Listens for Canvas changes until the returned function stops it, reconnecting when the socket drops. */
export function watchCanvasChanges(onChange: (change: CanvasChange) => void): () => void {
    let socket: WebSocket | undefined;
    let retry: ReturnType<typeof setTimeout> | undefined;
    let attempt = 0;
    let stopped = false;

    const connect = () => {
        socket = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/api/canvas`);
        socket.onopen = () => (attempt = 0);
        socket.onmessage = (event) => {
            const change = parseCanvasChange(event.data);
            if (change) onChange(change);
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
