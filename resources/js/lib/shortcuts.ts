/**
 * Shortcuts are written one way in code, `Mod+O` or `Alt+Enter` (Mod is ⌘ on a Mac, Ctrl elsewhere),
 * and shown the way the user's OS shows them: ⌘O on a Mac, Ctrl+O on Windows and Linux.
 */

type Platform = Navigator & { userAgentData?: { platform: string } };

export const isMac = /mac|iphone|ipad/i.test(
    (navigator as Platform).userAgentData?.platform ?? navigator.platform ?? '',
);

/** One action's shortcut on macOS and on Windows and Linux. */
export interface KeyBinding {
    mac: string;
    other: string;
}

/**
 * Every action's shortcut, in one place. ⌘ chords on a Mac, as VS Code has them; elsewhere the old
 * app's Alt chords, since Ctrl chords belong to the shell in a focused Terminal.
 */
export const keyTable = {
    openProject: { mac: 'Mod+O', other: 'Mod+O' },
    newWindow: { mac: 'Mod+T', other: 'Alt+Enter' },
    closeWindow: { mac: 'Mod+W', other: 'Alt+W' },
    // Focus moves as in a tiling window manager: ⌥⌘ arrows on a Mac, vim's H J K L elsewhere.
    focusLeft: { mac: 'Alt+Mod+ArrowLeft', other: 'Alt+H' },
    focusDown: { mac: 'Alt+Mod+ArrowDown', other: 'Alt+J' },
    focusUp: { mac: 'Alt+Mod+ArrowUp', other: 'Alt+K' },
    focusRight: { mac: 'Alt+Mod+ArrowRight', other: 'Alt+L' },
} satisfies Record<string, KeyBinding>;

export type KeyAction = keyof typeof keyTable;

/** The action's shortcut on this platform, as written in code: `Mod+T`, or `Alt+Enter`. */
export function shortcutFor(action: KeyAction, mac = isMac): string {
    const binding: KeyBinding = keyTable[action];
    return mac ? binding.mac : binding.other;
}

// macOS orders modifiers ⌃ ⌥ ⇧ ⌘ and writes them without separators.
const macOrder = ['Ctrl', 'Alt', 'Shift', 'Mod'];
const macSymbols: Record<string, string> = { Ctrl: '⌃', Alt: '⌥', Shift: '⇧', Mod: '⌘' };
const keySymbols: Record<string, string> = {
    Enter: '↩',
    Escape: 'Esc',
    Backspace: '⌫',
    ArrowLeft: '←',
    ArrowDown: '↓',
    ArrowUp: '↑',
    ArrowRight: '→',
};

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
