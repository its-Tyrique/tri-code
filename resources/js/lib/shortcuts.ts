/**
 * Shortcuts are written one way in code, `Alt+O` or `Mod+Enter` (Mod is ⌘ on a Mac, Ctrl elsewhere),
 * and shown the way the user's OS shows them: ⌥O on a Mac, Alt+O on Windows and Linux.
 */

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

/** The shortcut as one string, for running text and tooltips: `⌥O`, or `Alt+O`. */
export function shortcutLabel(shortcut: string, mac = isMac): string {
    return shortcutKeys(shortcut, mac).join(mac ? '' : '+');
}
