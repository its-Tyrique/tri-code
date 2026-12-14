import { describe, expect, test } from 'bun:test';
import { branchSummary, type Change, changeLabel, sideLetter, splitPath } from './git';

function change(code: string, path = 'a.rs'): Change {
    return { code, path, staged: code[0] !== ' ' && code[0] !== '?', unstaged: code[1] !== ' ' };
}

describe('changeLabel', () => {
    test('an untracked file is untracked', () => {
        expect(changeLabel('??')).toBe('Untracked');
    });

    test('a working-tree edit is modified, and an index addition is added', () => {
        expect(changeLabel(' M')).toBe('Modified');
        expect(changeLabel('A ')).toBe('Added');
    });

    test('a deletion wins over the other letter', () => {
        expect(changeLabel(' D')).toBe('Deleted');
        expect(changeLabel('MD')).toBe('Deleted');
    });

    test('a rename is a rename', () => {
        expect(changeLabel('R ')).toBe('Renamed');
    });
});

describe('branchSummary', () => {
    test('a clean branch reads ok', () => {
        expect(branchSummary({ branch: 'main', changes: [] })).toEqual({ branch: 'main', detail: 'clean', tone: 'ok' });
    });

    test('changed files read as a count, in warning', () => {
        const summary = branchSummary({
            branch: 'main',
            changes: [change(' M'), change('??', 'b')],
        });
        expect(summary).toEqual({ branch: 'main', detail: '2 changed', tone: 'warn' });
    });

    test('a detached HEAD is bad, whatever changed', () => {
        expect(branchSummary({ branch: 'HEAD (detached)', changes: [] }).tone).toBe('bad');
    });
});

describe('sideLetter', () => {
    test('each list shows its own side of the change', () => {
        expect(sideLetter(change('MD'), 'staged')).toEqual({ letter: 'M', tone: 'text-warning' });
        expect(sideLetter(change('MD'), 'unstaged')).toEqual({ letter: 'D', tone: 'text-destructive' });
    });

    test('an untracked file reads U, as a new one', () => {
        expect(sideLetter(change('??'), 'unstaged')).toEqual({ letter: 'U', tone: 'text-success' });
    });

    test('a rename is violet', () => {
        expect(sideLetter(change('R '), 'staged').tone).toBe('text-violet');
    });
});

describe('splitPath', () => {
    test('the folder keeps its slash, so the two read back as the path', () => {
        expect(splitPath('src/services/git.rs')).toEqual({ folder: 'src/services/', name: 'git.rs' });
    });

    test('a file at the top has no folder', () => {
        expect(splitPath('readme.md')).toEqual({ folder: '', name: 'readme.md' });
    });
});
