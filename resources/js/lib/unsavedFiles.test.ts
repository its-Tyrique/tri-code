import { describe, expect, test } from 'bun:test';
import { guardWindow, mayCloseWindow, mayQuit, reportUnsavedFiles, type UnsavedGuard } from './unsavedFiles';

function guard(hasUnsaved: boolean, answer: boolean): UnsavedGuard & { asked: number } {
    return {
        asked: 0,
        hasUnsavedFiles: () => hasUnsaved,
        async settle() {
            this.asked += 1;
            return answer;
        },
    };
}

describe('closing a Window', () => {
    test('one with nothing unsaved closes without asking', async () => {
        const clean = guard(false, false);
        const stop = guardWindow(1, clean);
        expect(await mayCloseWindow(1)).toBe(true);
        expect(clean.asked).toBe(0);
        stop();
    });

    test('one with unsaved files closes only if the user goes ahead', async () => {
        const stop = guardWindow(2, guard(true, false));
        expect(await mayCloseWindow(2)).toBe(false);
        stop();
        expect(await mayCloseWindow(2)).toBe(true);
    });
});

test('quitting asks each Window with unsaved files, stopping at a Cancel', async () => {
    const first = guard(true, false);
    const second = guard(true, true);
    const stops = [guardWindow(3, first), guardWindow(4, second)];

    expect(await mayQuit()).toBe(false);
    expect(second.asked).toBe(0);
    stops.forEach((stop) => stop());
});

test('the server hears only when unsaved files come or go', () => {
    // Earlier tests' Windows are gone: start from the server knowing of nothing unsaved.
    reportUnsavedFiles(() => {});
    const sent: boolean[] = [];
    let dirty = true;
    const stop = guardWindow(5, { hasUnsavedFiles: () => dirty, settle: async () => true });

    reportUnsavedFiles((has) => sent.push(has));
    reportUnsavedFiles((has) => sent.push(has));
    dirty = false;
    reportUnsavedFiles((has) => sent.push(has));

    expect(sent).toEqual([true, false]);
    stop();
});
