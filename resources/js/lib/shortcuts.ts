/**
 * Shortcuts are written one way in code, `Mod+O` or `Alt+Enter` (Mod is ⌘ on a Mac, Ctrl elsewhere),
 * and shown the way the user's OS shows them: ⌘O on a Mac, Ctrl+O on Windows and Linux.
 */

/** Open project, as in VS Code. */
export const openProjectShortcut = 'Mod+O';

type Platform = Navigator & { userAgentData?: { platform: string } };

export const isMac = /mac|iphone|ipad/i.test(
    (navigator as Platform).userAgentData?.platform ?? navigator.platform ?? '',
);

// macOS orders modifiers ⌃ ⌥ ⇧ ⌘ and writes them without separators.
const macOrder = ['Ctrl', 'Alt', 'Shift', 'Mod'];
const macSymbols: Record<string, string> = { Ctrl: '⌃', Alt: '⌥', Shift: '⇧', Mod: '⌘' };
const keySymbols: Record<string, string> = { Enter: '↩', Escape: 'Esc', Backspace: '⌫', ArrowUp: '↑', ArrowDown: '↓' };

/** The parts of a shortcut as the OS shows them, one per keycap. */
export function shortcutKeys(shortcut: string, mac = isMac): string[] {
    const parts = shortcut.split('+');
    const key = parts.pop() ?? '';
    const modifiers = parts.map((part) => (part === 'Mod' && !mac ? 'Ctrl' : part));

    if (!mac) return [...modifiers, key];

    const sorted = [...modifiers].sort((a, b) => macOrder.indexOf(a) - macOrder.indexOf(b));
    return [...sorted.map((modifier) => macSymbols[modifier] ?? modifier), keySymbols[key] ?? key];
}

/** The shortcut as one string, for running text and tooltips: `⌘O`, or `Ctrl+O`. */
export function shortcutLabel(shortcut: string, mac = isMac): string {
    return shortcutKeys(shortcut, mac).join(mac ? '' : '+');
}

/** Whether a key press is the shortcut, with exactly its modifiers. Letters match by key position, so ⌥ doesn't turn O into ø. */
export function matchesShortcut(event: KeyboardEvent, shortcut: string, mac = isMac): boolean {
    const parts = shortcut.split('+');
    const key = parts.pop() ?? '';
    const wants = (modifier: string) => parts.includes(modifier);
    const isKey = /^[A-Z]$/.test(key) ? event.code === `Key${key}` : event.key === key;

    return (
        isKey &&
        event.altKey === wants('Alt') &&
        event.shiftKey === wants('Shift') &&
        event.metaKey === (mac ? wants('Mod') : false) &&
        event.ctrlKey === (mac ? wants('Ctrl') : wants('Mod') || wants('Ctrl'))
    );
}
