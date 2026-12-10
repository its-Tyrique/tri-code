import { describe, expect, test } from 'bun:test';
import { clampGap, fontStack } from './theme';

const max = 64;

describe('clampGap', () => {
    test('a whole px inside the range is the gap', () => {
        expect(clampGap(20, 12, max)).toBe(20);
    });

    test('a gap past the largest is held at it', () => {
        expect(clampGap(max + 10, 12, max)).toBe(max);
    });

    test('a negative gap is held at 0', () => {
        expect(clampGap(-4, 12, max)).toBe(0);
    });

    test('a fraction is rounded to a whole px', () => {
        expect(clampGap(7.6, 12, max)).toBe(8);
    });

    test('an empty or non-number field keeps the gap it had', () => {
        expect(clampGap(Number.NaN, 12, max)).toBe(12);
    });
});

describe('fontStack', () => {
    test('a named font comes first, then the default', () => {
        expect(fontStack('Iosevka', 'monospace')).toBe('"Iosevka", monospace');
    });

    test('no name is the default alone', () => {
        expect(fontStack(null, 'monospace')).toBe('monospace');
    });
});
