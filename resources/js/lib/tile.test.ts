import { describe, expect, test } from 'bun:test';
import { tile } from './tile';

describe('tile', () => {
    test('no Windows take no room', () => {
        expect(tile(0, 0.55, 1000, 600, 12)).toEqual([]);
    });

    test('one Window fills the Canvas inside the gap', () => {
        expect(tile(1, 0.55, 1000, 600, 12)).toEqual([{ x: 12, y: 12, width: 976, height: 576 }]);
    });

    test('two Windows split the width: the main one takes the ratio, the other the rest', () => {
        // (976 - 12) * 0.55 = 530.2 wide, then a gap, then 976 - 530.2 - 12 = 433.8.
        expect(tile(2, 0.55, 1000, 600, 12)).toEqual([
            { x: 12, y: 12, width: 530, height: 576 },
            { x: 554, y: 12, width: 434, height: 576 },
        ]);
    });

    test('three Windows stack the second and third evenly beside the main one', () => {
        // (576 - 12) / 2 = 282 high each, a gap apart.
        expect(tile(3, 0.55, 1000, 600, 12)).toEqual([
            { x: 12, y: 12, width: 530, height: 576 },
            { x: 554, y: 12, width: 434, height: 282 },
            { x: 554, y: 306, width: 434, height: 282 },
        ]);
    });

    test('a Canvas smaller than its gaps gives no negative sizes to the main Window', () => {
        expect(tile(1, 0.55, 10, 10, 12)).toEqual([{ x: 12, y: 12, width: 0, height: 0 }]);
    });
});
