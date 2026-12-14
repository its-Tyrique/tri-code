import { describe, expect, test } from 'bun:test';
import { droppedText, quotePath } from './fileDrop';

describe('a dropped file', () => {
    test('a plain path stays bare', () => {
        expect(quotePath('/Users/me/spec.pdf')).toBe('/Users/me/spec.pdf');
    });

    test('a path with a space or a shell character is single-quoted', () => {
        expect(quotePath('/Users/me/Screen Shot.png')).toBe(`'/Users/me/Screen Shot.png'`);
        expect(quotePath('/tmp/a&b$(x).pdf')).toBe(`'/tmp/a&b$(x).pdf'`);
        expect(quotePath(`/tmp/it's.pdf`)).toBe(`'/tmp/it'\\''s.pdf'`);
    });

    test('several types a space apart, with one after', () => {
        expect(droppedText(['/a.pdf', '/b c.png'])).toBe(`/a.pdf '/b c.png' `);
    });
});
