import { describe, expect, test } from 'bun:test';
import { neighbour, type Rect } from './neighbour';

// Main + stack of two, as tile() lays out 3 Windows in 1200 × 800 with a 12px gap.
const mainAndStack: Rect[] = [
    { x: 12, y: 12, w: 650, h: 776 },
    { x: 674, y: 12, w: 514, h: 382 },
    { x: 674, y: 406, w: 514, h: 382 },
];

// A 2 × 2 grid.
const grid: Rect[] = [
    { x: 0, y: 0, w: 100, h: 100 },
    { x: 110, y: 0, w: 100, h: 100 },
    { x: 0, y: 110, w: 100, h: 100 },
    { x: 110, y: 110, w: 100, h: 100 },
];

describe('neighbour', () => {
    test('the stack is to the right of the main Window, nothing above or below it', () => {
        expect(neighbour(mainAndStack, 0, 'right')).toBe(1);
        expect(neighbour(mainAndStack, 0, 'left')).toBe(-1);
        expect(neighbour(mainAndStack, 0, 'up')).toBe(-1);
        expect(neighbour(mainAndStack, 0, 'down')).toBe(-1);
    });

    test('the stack moves up and down, and left back to the main Window', () => {
        expect(neighbour(mainAndStack, 1, 'down')).toBe(2);
        expect(neighbour(mainAndStack, 1, 'up')).toBe(-1);
        expect(neighbour(mainAndStack, 2, 'up')).toBe(1);
        expect(neighbour(mainAndStack, 2, 'left')).toBe(0);
        expect(neighbour(mainAndStack, 1, 'right')).toBe(-1);
    });

    test('a grid moves along rows and columns, never diagonally', () => {
        expect(neighbour(grid, 0, 'right')).toBe(1);
        expect(neighbour(grid, 0, 'down')).toBe(2);
        expect(neighbour(grid, 3, 'up')).toBe(1);
        expect(neighbour(grid, 3, 'left')).toBe(2);
        expect(neighbour(grid, 1, 'left')).toBe(0);
    });

    test('hidden Windows are skipped, and a lost focus starts at the first Window', () => {
        const withHidden = [...mainAndStack.slice(0, 1), { x: 0, y: 0, w: 0, h: 0 }, mainAndStack[2]];
        expect(neighbour(withHidden, 0, 'right')).toBe(2);
        expect(neighbour(mainAndStack, 9, 'right')).toBe(0);
        expect(neighbour([], 0, 'right')).toBe(-1);
    });
});
