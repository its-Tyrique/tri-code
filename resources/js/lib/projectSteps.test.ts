import { describe, expect, test } from 'bun:test';
import { stepFrom, stepTo } from './projectSteps';

describe('stepping between Projects', () => {
    test('goes on and back in the sidebar order, going round', () => {
        expect(stepFrom([1, 2, 3], 2, 1)).toBe(3);
        expect(stepFrom([1, 2, 3], 3, 1)).toBe(1);
        expect(stepFrom([1, 2, 3], 1, -1)).toBe(3);
        expect(stepFrom([1, 2, 3], null, 1)).toBe(1);
        expect(stepFrom([], 1, 1)).toBeUndefined();
    });

    test('the rows either side of the open one carry the keys', () => {
        expect(stepTo([1, 2, 3, 4], 2, 1)).toBe('previous');
        expect(stepTo([1, 2, 3, 4], 2, 3)).toBe('next');
        expect(stepTo([1, 2, 3, 4], 2, 4)).toBeUndefined();
        expect(stepTo([1, 2, 3, 4], 2, 2)).toBeUndefined();
    });
});
