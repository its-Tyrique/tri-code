import { describe, expect, test } from 'bun:test';
import { minimizedLast, onCanvas } from './canvasWindows';

const window = (id: number, over: { minimizedAt?: string; isMaximized?: boolean } = {}) => ({
    id,
    minimizedAt: over.minimizedAt ?? null,
    isMaximized: over.isMaximized ?? false,
});

describe('the Canvas', () => {
    test('leaves Minimised Windows off', () => {
        const windows = [window(1), window(2, { minimizedAt: '2026-12-14T10:00:00Z' }), window(3)];
        expect(onCanvas(windows, 1).map((shown) => shown.id)).toEqual([1, 3]);
    });

    test('shows only the Maximised Window while it is focused', () => {
        const windows = [window(1), window(2, { isMaximized: true })];
        expect(onCanvas(windows, 2).map((shown) => shown.id)).toEqual([2]);
        expect(onCanvas(windows, 1).map((shown) => shown.id)).toEqual([1, 2]);
    });

    test('brings back the Window Minimised last', () => {
        const windows = [
            window(1, { minimizedAt: '2026-12-14T10:00:00Z' }),
            window(2, { minimizedAt: '2026-12-14T11:00:00Z' }),
            window(3),
        ];
        expect(minimizedLast(windows)?.id).toBe(2);
        expect(minimizedLast([window(1)])).toBeUndefined();
    });
});
