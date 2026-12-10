import { describe, expect, test } from 'bun:test';
import { branchSummary, changeLabel } from './git';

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
            changes: [
                { code: ' M', path: 'a.rs' },
                { code: '??', path: 'b' },
            ],
        });
        expect(summary).toEqual({ branch: 'main', detail: '2 changed', tone: 'warn' });
    });

    test('a detached HEAD is bad, whatever changed', () => {
        expect(branchSummary({ branch: 'HEAD (detached)', changes: [] }).tone).toBe('bad');
    });
});
