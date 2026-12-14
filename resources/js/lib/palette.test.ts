import { describe, expect, test } from 'bun:test';
import { fuzzy, remember, search, type PaletteCommand } from './palette';

const command = (id: string, title: string, group: string, hint?: string): PaletteCommand => ({
    id,
    title,
    group,
    hint,
    run: () => {},
});

const commands = [
    command('close', 'Close window', 'Window'),
    command('minimize', 'Minimise window', 'Window'),
    command('settings', 'Open settings', 'App'),
    command('project-2', 'body-logic-site', 'Switch project', '/Users/me/Personal/body-logic-site'),
];

describe('the Command Palette', () => {
    test('matches the letters in order, word starts and runs first', () => {
        expect(fuzzy('cw', 'Close window')?.indexes).toEqual([0, 6]);
        expect(fuzzy('wc', 'Close window')).toBeNull();
        expect(fuzzy('clo', 'Close window')!.score).toBeGreaterThan(fuzzy('clo', 'Cancel local')!.score);
    });

    test('the empty box lists recent picks, then every group', () => {
        const sections = search(commands, '', ['settings']);
        expect(sections.map((section) => section.head)).toEqual(['Recent', 'Window', 'App', 'Switch project']);
        expect(sections[0].rows.map((row) => row.command.id)).toEqual(['settings']);
    });

    test('typing lists title matches best first, then hint matches', () => {
        const ids = search(commands, 'win', []).flatMap((section) => section.rows.map((row) => row.command.id));
        expect(ids).toEqual(['close', 'minimize']);
        const byHint = search(commands, 'personal', [])[0].rows.map((row) => row.command.id);
        expect(byHint).toEqual(['project-2']);
        expect(search(commands, 'zzz', [])).toEqual([]);
    });

    test('a pick moves to the front of the recent ones', () => {
        expect(remember(['a', 'b', 'c'], 'c')).toEqual(['c', 'a', 'b']);
    });
});
