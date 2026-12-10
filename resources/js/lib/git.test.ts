import { describe, expect, test } from 'bun:test';
import { changeLabel } from './git';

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
