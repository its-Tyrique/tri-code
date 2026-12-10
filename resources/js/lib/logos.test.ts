import { describe, expect, test } from 'bun:test';
import { logoUrl, previewUrl } from './logos';

describe('logoUrl', () => {
    test('the Auto icon is its own URL, so it is not cached as a chosen file', () => {
        expect(logoUrl(3, null)).toBe('/projects/3/logo?v=auto');
    });

    test('a chosen logo is named in the query, with its path encoded', () => {
        expect(logoUrl(3, 'public/logo.svg')).toBe('/projects/3/logo?v=public%2Flogo.svg');
    });
});

describe('previewUrl', () => {
    test('a candidate is previewed by its file, whatever the Project chose', () => {
        expect(previewUrl(3, 'assets/brand mark.png')).toBe('/projects/3/logo?file=assets%2Fbrand%20mark.png');
    });
});
