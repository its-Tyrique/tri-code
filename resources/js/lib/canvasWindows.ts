// Which of a workspace's Windows the Canvas draws: a Minimised Window is off it, and a Maximised one
// fills it alone while it is the focused Window.

interface Placed {
    id: number;
    minimizedAt: string | null;
    isMaximized: boolean;
}

/** The Windows on the Canvas, in tiling order: only the Maximised one when it is focused. */
export function onCanvas<W extends Placed>(windows: W[], focusedWindowId: number | null): W[] {
    const shown = windows.filter((window) => window.minimizedAt === null);
    const maximized = shown.find((window) => window.isMaximized && window.id === focusedWindowId);
    return maximized ? [maximized] : shown;
}

/** The Window Minimised last, which Restore brings back; none when no Window is. */
export function minimizedLast<W extends Placed>(windows: W[]): W | undefined {
    return windows
        .filter((window) => window.minimizedAt !== null)
        .reduce<W | undefined>(
            (last, window) => (last && last.minimizedAt! >= window.minimizedAt! ? last : window),
            undefined,
        );
}
