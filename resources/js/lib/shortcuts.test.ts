import { describe, expect, test } from 'bun:test';
import { keyTable, matchesShortcut, shortcutFor, shortcutLabel } from './shortcuts';

function keydown(init: KeyboardEventInit & { code?: string }): KeyboardEvent {
    return {
        key: '',
        code: '',
        altKey: false,
        shiftKey: false,
        metaKey: false,
        ctrlKey: false,
        ...init,
    } as KeyboardEvent;
}

describe('the key table', () => {
    test('a Mac gets the ⌘ chords', () => {
        expect(shortcutFor('newWindow', true)).toBe('Mod+T');
        expect(shortcutFor('closeWindow', true)).toBe('Mod+W');
        expect(shortcutLabel(shortcutFor('newWindow', true), true)).toBe('⌘T');
        expect(shortcutLabel(shortcutFor('closeWindow', true), true)).toBe('⌘W');
    });

    test('Windows and Linux get the Alt chords, leaving Ctrl to the shell', () => {
        expect(shortcutFor('newWindow', false)).toBe('Alt+Enter');
        expect(shortcutFor('closeWindow', false)).toBe('Alt+W');
        expect(shortcutLabel(shortcutFor('newWindow', false), false)).toBe('Alt+Enter');
        expect(shortcutLabel(shortcutFor('openProject', false), false)).toBe('Ctrl+O');
    });

    test('every action has a shortcut on each platform', () => {
        for (const binding of Object.values(keyTable)) {
            expect(binding.mac).not.toBe('');
            expect(binding.other).not.toBe('');
        }
    });

    test('a key press matches its own platform’s shortcut only', () => {
        const commandT = keydown({ key: 't', code: 'KeyT', metaKey: true });
        const altEnter = keydown({ key: 'Enter', code: 'Enter', altKey: true });

        expect(matchesShortcut(commandT, shortcutFor('newWindow', true), true)).toBe(true);
        expect(matchesShortcut(altEnter, shortcutFor('newWindow', false), false)).toBe(true);
        expect(matchesShortcut(altEnter, shortcutFor('newWindow', true), true)).toBe(false);
        expect(matchesShortcut(keydown({ key: 'w', code: 'KeyW', ctrlKey: true }), 'Alt+W', false)).toBe(false);
    });
});
