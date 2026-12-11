// The Windows the user is closing. Closing ends their Terminals on purpose, so the Terminal does not
// write "process exited" into a window that is going away (the legacy app closed it without a word).
const closing = new Set<number>();

/** Marks a Window as being closed by the user, before the request that ends its Terminal goes out. */
export function markClosing(windowId: number) {
    closing.add(windowId);
}

/** Clears the mark, when the close did not go through and the Window stays. */
export function unmarkClosing(windowId: number) {
    closing.delete(windowId);
}

/** Whether the user is closing the Window, so its Terminal's end is expected. */
export function isClosing(windowId: number): boolean {
    return closing.has(windowId);
}
