import { describe, expect, test } from 'bun:test';
import { heldKeys, HoldClock, isAlone, isHoldModifier } from './holdHints';

const key = (code: string, over: Partial<KeyboardEvent> = {}) =>
    ({ code, key: code, altKey: false, ctrlKey: false, metaKey: false, shiftKey: false, ...over }) as KeyboardEvent;
const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

describe('Hold Hints', () => {
    test('the Hotkey Modifier is ⌘ on a Mac and Alt elsewhere, never AltGr', () => {
        expect(isHoldModifier(key('MetaLeft'), true)).toBe(true);
        expect(isHoldModifier(key('AltLeft'), true)).toBe(false);
        expect(isHoldModifier(key('AltRight'), false)).toBe(true);
        expect(isHoldModifier(key('AltRight', { key: 'AltGraph' }), false)).toBe(false);
    });

    test('the modifier counts only when it goes down alone', () => {
        expect(isAlone(key('MetaLeft', { metaKey: true }), true)).toBe(true);
        expect(isAlone(key('MetaLeft', { metaKey: true, shiftKey: true }), true)).toBe(false);
        expect(isAlone(key('AltLeft', { altKey: true, ctrlKey: true }), false)).toBe(false);
    });

    test('a held key is drawn without the modifier being held', () => {
        expect(heldKeys('Mod+O', true)).toEqual(['O']);
        expect(heldKeys('Ctrl+Mod+1', true)).toEqual(['⌃', '1']);
        expect(heldKeys('Alt+Shift+W', true)).toEqual(['⌥', '⇧', 'W']);
        expect(heldKeys('Alt+H', false)).toEqual(['H']);
        expect(heldKeys('Mod+O', false)).toEqual(['Ctrl', 'O']);
    });

    test('holding shows them after the delay; a chord inside it never does; letting go hides them', async () => {
        const seen: boolean[] = [];
        const clock = new HoldClock((shown) => seen.push(shown), 20);

        clock.down();
        clock.chord();
        await wait(40);
        clock.up();
        expect(seen).toEqual([false]);

        seen.length = 0;
        clock.down();
        await wait(40);
        clock.up();
        expect(seen).toEqual([true, false]);
    });
});
