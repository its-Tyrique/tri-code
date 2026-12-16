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
    // The old app's: a new Worktree of the open Project's repo.
    newWorktree: { mac: 'Alt+Shift+W', other: 'Alt+Shift+W' },
    settings: { mac: 'Mod+,', other: 'Mod+,' },
    // Main's Alt+X; on a Mac ⌘K, since ⌘X is Cut.
    palette: { mac: 'Mod+K', other: 'Alt+X' },
    // As VS Code has it: Mod+B on a Mac; elsewhere Alt, since Ctrl+B belongs to the shell.
    sidebar: { mac: 'Mod+B', other: 'Alt+B' },
    // Main's: the previous or next Project in the sidebar's order.
    projectPrevious: { mac: 'Mod+[', other: 'Alt+[' },
    projectNext: { mac: 'Mod+]', other: 'Alt+]' },
    newWindow: { mac: 'Mod+T', other: 'Alt+Enter' },
    // The old app's New shell: the Hotkey Modifier and Enter. Opens the same shell as New Window.
    newShell: { mac: 'Mod+Enter', other: 'Alt+Enter' },
    // Main's: a new Editor Window. Alt on a Mac too, since ⌘E is find-with-selection there.
    newEditor: { mac: 'Alt+E', other: 'Alt+E' },
    closeWindow: { mac: 'Mod+W', other: 'Alt+W' },
    // The old app's – ▢ on a Window's title bar, and Shift+N bringing back the one Minimised last.
    minimizeWindow: { mac: 'Mod+N', other: 'Alt+N' },
    maximizeWindow: { mac: 'Mod+F', other: 'Alt+F' },
    restoreWindow: { mac: 'Mod+Shift+N', other: 'Alt+Shift+N' },
    // In the Git Window's message box; in a text field it wins over New shell.
    commit: { mac: 'Mod+Enter', other: 'Mod+Enter' },
    // Focus moves between the workspace's Windows as in a tiling window manager: ⌘ arrows on a Mac
    // (taking them from the shell, where they would jump along the line), vim's H J K L elsewhere.
    focusLeft: { mac: 'Mod+ArrowLeft', other: 'Alt+H' },
    focusDown: { mac: 'Mod+ArrowDown', other: 'Alt+J' },
    focusUp: { mac: 'Mod+ArrowUp', other: 'Alt+K' },
    focusRight: { mac: 'Mod+ArrowRight', other: 'Alt+L' },
    goToWorkspace1: { mac: 'Mod+1', other: 'Alt+1' },
    goToWorkspace2: { mac: 'Mod+2', other: 'Alt+2' },
    goToWorkspace3: { mac: 'Mod+3', other: 'Alt+3' },
    goToWorkspace4: { mac: 'Mod+4', other: 'Alt+4' },
    // ⌃⌘, since macOS keeps ⌘⇧3, ⌘⇧4 and ⌘⇧5 for screenshots.
    sendToWorkspace1: { mac: 'Ctrl+Mod+1', other: 'Alt+Shift+1' },
    sendToWorkspace2: { mac: 'Ctrl+Mod+2', other: 'Alt+Shift+2' },
    sendToWorkspace3: { mac: 'Ctrl+Mod+3', other: 'Alt+Shift+3' },
    sendToWorkspace4: { mac: 'Ctrl+Mod+4', other: 'Alt+Shift+4' },
} satisfies Record<string, KeyBinding>;

export type KeyAction = keyof typeof keyTable;

/** A Project's four workspaces, 0 to 3; people see them numbered 1 to 4. */
export const workspaces = [0, 1, 2, 3] as const;

/** The key action that goes to, or sends the focused Window to, a workspace (0 to 3). */
export function workspaceAction(kind: 'goToWorkspace' | 'sendToWorkspace', workspace: number): KeyAction {
    return `${kind}${workspace + 1}` as KeyAction;
}

/** The workspace (0 to 3) whose go-to or send shortcut the key press is, if any. */
export function workspaceOf(
    event: KeyboardEvent,
    kind: 'goToWorkspace' | 'sendToWorkspace',
    mac = isMac,
): number | undefined {
    return workspaces.find((workspace) =>
        matchesShortcut(event, shortcutFor(workspaceAction(kind, workspace), mac), mac),
    );
}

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

/**
 * Whether a key press is the shortcut, with exactly its modifiers. Letters and digits match by key
 * position, so ⌥ doesn't turn O into ø, nor ⇧ turn 1 into !.
 */
export function matchesShortcut(event: KeyboardEvent, shortcut: string, mac = isMac): boolean {
    const parts = shortcut.split('+');
    const key = parts.pop() ?? '';
    const wants = (modifier: string) => parts.includes(modifier);
    const isKey = /^[A-Z]$/.test(key)
        ? event.code === `Key${key}`
        : /^[0-9]$/.test(key)
          ? event.code === `Digit${key}`
          : event.key === key;

    return (
        isKey &&
        event.altKey === wants('Alt') &&
        event.shiftKey === wants('Shift') &&
        event.metaKey === (mac ? wants('Mod') : false) &&
        event.ctrlKey === (mac ? wants('Ctrl') : wants('Mod') || wants('Ctrl'))
    );
}
