// Hold Hints, as main has them: hold the Hotkey Modifier (⌘ on a Mac, Alt elsewhere) with no other
// key for 120 ms and each control's icon turns into its key, in the same box (`HoldFace.svelte`).
// Letting go hides them. A chord pressed inside those 120 ms runs as always and draws nothing, so a
// quick ⌘W stays instant and silent. The reactive state is in `hold.svelte.ts`; this is the logic.

import { shortcutKeys } from './shortcuts';

/** How long the modifier must be held before the hints appear. */
export const HOLD_MS = 120;

type KeyEventLike = Pick<KeyboardEvent, 'code' | 'key' | 'altKey' | 'ctrlKey' | 'metaKey' | 'shiftKey'>;

/** The Hotkey Modifier itself, as a key event: ⌘ on a Mac, Alt elsewhere (AltGr is another key). */
export function isHoldModifier(event: KeyEventLike, mac: boolean): boolean {
    if (event.key === 'AltGraph') return false;
    return mac
        ? event.code === 'MetaLeft' || event.code === 'MetaRight'
        : event.code === 'AltLeft' || event.code === 'AltRight';
}

/** Whether the modifier went down alone: with Shift or Ctrl already down, it starts a chord. */
export function isAlone(event: KeyEventLike, mac: boolean): boolean {
    const others = mac ? event.altKey || event.ctrlKey : event.metaKey || event.ctrlKey;
    return isHoldModifier(event, mac) && !others && !event.shiftKey;
}

/** The keys to draw during a hold: a shortcut's keys without the modifier being held. */
export function heldKeys(shortcut: string, mac: boolean): string[] {
    const held = mac ? '⌘' : 'Alt';
    const keys = shortcutKeys(shortcut, mac);
    const without = keys.filter((key) => key !== held && key !== 'Mod');
    return without.length > 0 ? without : keys;
}

/**
 * The hold's clock: `down` starts it, `chord` (another key) stops this hold from ever showing, and
 * `up` (letting go, or the window losing focus) hides them. `onChange` hears when they show or hide.
 */
export class HoldClock {
    private isDown = false;
    private isChorded = false;
    private timer: ReturnType<typeof setTimeout> | undefined;

    constructor(
        private readonly onChange: (shown: boolean) => void,
        private readonly ms = HOLD_MS,
    ) {}

    down(): void {
        if (this.isDown) return;
        this.isDown = true;
        this.isChorded = false;
        clearTimeout(this.timer);
        this.timer = setTimeout(() => {
            if (this.isDown && !this.isChorded) this.onChange(true);
        }, this.ms);
    }

    chord(): void {
        if (!this.isDown) return;
        this.isChorded = true;
        clearTimeout(this.timer);
    }

    up(): void {
        const wasDown = this.isDown;
        this.isDown = false;
        this.isChorded = false;
        clearTimeout(this.timer);
        if (wasDown) this.onChange(false);
    }
}
