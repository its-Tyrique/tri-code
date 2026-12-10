import { describe, expect, test } from 'bun:test';
import { BACKDROPS, backdropCss } from './backdrop';

describe('backdropCss', () => {
    test('the plain canvas has no picture behind it', () => {
        expect(backdropCss('none', '#7aa2f7')).toBe('var(--canvas)');
    });

    test('a preset is drawn from the Project colour', () => {
        expect(backdropCss('aurora', '#f7768e')).toContain('#f7768e');
        expect(backdropCss('rings', '#f7768e')).toContain('#f7768e');
    });

    test('Dusk uses the theme colours, not the Project colour', () => {
        expect(backdropCss('dusk', '#f7768e')).not.toContain('#f7768e');
        expect(backdropCss('dusk', '#f7768e')).toContain('var(--dusk-a)');
    });

    test('an unknown preset draws the plain canvas', () => {
        expect(backdropCss('wallpaper.png', '#7aa2f7')).toBe('var(--canvas)');
    });

    test('there are the five presets the server accepts', () => {
        expect(BACKDROPS.map((backdrop) => backdrop.id)).toEqual(['none', 'aurora', 'blueprint', 'rings', 'dusk']);
    });
});
