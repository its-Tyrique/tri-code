import { describe, expect, test } from 'bun:test';
import { isClosing, markClosing, unmarkClosing } from './closing';

describe('closing marks', () => {
    test('a Window is closing once it is marked, and not before', () => {
        expect(isClosing(101)).toBe(false);
        markClosing(101);
        expect(isClosing(101)).toBe(true);
    });

    test('a close that did not go through clears its mark, so the Window keeps its ending', () => {
        markClosing(102);
        unmarkClosing(102);
        expect(isClosing(102)).toBe(false);
    });

    test('marks are per Window', () => {
        markClosing(103);
        expect(isClosing(104)).toBe(false);
    });
});
