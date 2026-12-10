import { describe, expect, test } from 'bun:test';
import { surfaceStyle } from './transparency';

describe('surfaceStyle', () => {
    test('an opaque surface takes no inline style, so its class colour shows', () => {
        expect(surfaceStyle('background', 0, false)).toBe('');
        expect(surfaceStyle('background', 0, true)).toBe('');
    });

    test('a transparency mixes the colour toward clear by the rest of it', () => {
        expect(surfaceStyle('background', 40, false)).toBe(
            'background: color-mix(in srgb, var(--background) 60%, transparent)',
        );
    });

    test('a frosted surface blurs what is behind it', () => {
        expect(surfaceStyle('card', 20, true)).toContain('backdrop-filter: blur(12px)');
    });

    test('the token chooses the colour', () => {
        expect(surfaceStyle('sidebar', 10, false)).toContain('var(--sidebar) 90%');
    });
});
