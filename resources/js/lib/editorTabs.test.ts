import { describe, expect, test } from 'bun:test';
import { closeTab, keepTab, noTabs, openTab, type Tabs } from './editorTabs';

describe('openTab', () => {
    test('a single click opens a Preview Tab that the next single click replaces', () => {
        const first = openTab(noTabs, 'a.rs', false);
        expect(first).toEqual({ openPaths: ['a.rs'], activePath: 'a.rs', previewPath: 'a.rs' });

        const second = openTab(first, 'b.rs', false);
        expect(second).toEqual({ openPaths: ['b.rs'], activePath: 'b.rs', previewPath: 'b.rs' });
    });

    test('a double-click keeps the file in a tab of its own', () => {
        const kept = openTab(noTabs, 'a.rs', true);
        expect(kept.previewPath).toBeNull();

        const next = openTab(kept, 'b.rs', false);
        expect(next.openPaths).toEqual(['a.rs', 'b.rs']);
        expect(next.previewPath).toBe('b.rs');
    });

    test('double-clicking the previewed file keeps it', () => {
        const previewed = openTab(noTabs, 'a.rs', false);
        expect(openTab(previewed, 'a.rs', true).previewPath).toBeNull();
    });

    test('a file already open is shown, not opened twice', () => {
        const tabs: Tabs = { openPaths: ['a.rs', 'b.rs'], activePath: 'b.rs', previewPath: null };
        expect(openTab(tabs, 'a.rs', false)).toEqual({ ...tabs, activePath: 'a.rs' });
    });

    test('a new tab goes after the one shown', () => {
        const tabs: Tabs = { openPaths: ['a.rs', 'b.rs'], activePath: 'a.rs', previewPath: null };
        expect(openTab(tabs, 'c.rs', true).openPaths).toEqual(['a.rs', 'c.rs', 'b.rs']);
    });
});

test('keepTab keeps only the Preview Tab', () => {
    const previewed = openTab(noTabs, 'a.rs', false);
    expect(keepTab(previewed, 'a.rs').previewPath).toBeNull();
    expect(keepTab(previewed, 'b.rs')).toBe(previewed);
});

describe('closeTab', () => {
    const tabs: Tabs = { openPaths: ['a.rs', 'b.rs', 'c.rs'], activePath: 'b.rs', previewPath: 'b.rs' };

    test('closing the shown tab shows the one after it, else the one before', () => {
        expect(closeTab(tabs, 'b.rs')).toEqual({ openPaths: ['a.rs', 'c.rs'], activePath: 'c.rs', previewPath: null });
        const last = { ...tabs, activePath: 'c.rs' };
        expect(closeTab(last, 'c.rs').activePath).toBe('b.rs');
    });

    test('closing another tab leaves the shown one', () => {
        expect(closeTab(tabs, 'a.rs').activePath).toBe('b.rs');
    });

    test('closing the last tab shows nothing', () => {
        expect(closeTab({ openPaths: ['a.rs'], activePath: 'a.rs', previewPath: null }, 'a.rs')).toEqual(noTabs);
    });
});
