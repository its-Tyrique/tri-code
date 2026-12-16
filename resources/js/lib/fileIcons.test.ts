import { describe, expect, test } from 'bun:test';
import { fileIcon, folderOf, kindOf, shade } from './fileIcons';

describe('kindOf', () => {
    test('a whole file name wins over its extension', () => {
        expect(kindOf('package.json')).toBe('npm');
        expect(kindOf('Cargo.toml')).toBe('cargo');
        expect(kindOf('README.md')).toBe('readme');
    });

    test('by pattern, then extension in any case; unknown or none is a plain file', () => {
        expect(kindOf('vite.config.ts')).toBe('vite');
        expect(kindOf('.env.local')).toBe('env');
        expect(kindOf('SHOT.PNG')).toBe('image');
        expect(kindOf('notes.xyz')).toBe('file');
        expect(kindOf('.bashrc')).toBe('file');
    });
});

test('known folder names have a colour and badge, any case', () => {
    expect(folderOf('src')?.[1]).toBe('code');
    expect(folderOf('Docs')?.[1]).toBe('lines');
    expect(folderOf('misc')).toBeUndefined();
});

test('a name that is also an object property is a plain file or folder', () => {
    expect(kindOf('constructor')).toBe('file');
    expect(kindOf('a.constructor')).toBe('file');
    expect(folderOf('__proto__')).toBeUndefined();
    expect(fileIcon('constructor', true)).toStartWith('<svg');
});

describe('fileIcon', () => {
    test('draws an SVG for any file, known or not', () => {
        expect(fileIcon('main.rs', false)).toStartWith('<svg');
        expect(fileIcon('notes.xyz', false)).toStartWith('<svg');
    });

    test('a named folder takes its colour; an open one goes hollow', () => {
        const colour = shade(folderOf('src')![0], 0.22);
        expect(fileIcon('src', true)).toContain(colour);
        expect(fileIcon('src', true, true)).toContain('fill="none"');
        expect(fileIcon('misc', true)).not.toContain(colour);
    });
});
