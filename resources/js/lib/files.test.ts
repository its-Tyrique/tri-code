import { describe, expect, test } from 'bun:test';
import { fileChip, formatSize, gitColour, joinPath, splitFilePath } from './files';

describe('fileChip', () => {
    test('is the extension’s first two letters, coloured by type', () => {
        expect(fileChip('main.rs')).toEqual({ label: 'rs', colour: '#ff9e64' });
        expect(fileChip('Editor.svelte').label).toBe('sv');
        expect(fileChip('notes.TXT')).toEqual({ label: 'tx', colour: 'var(--muted-foreground)' });
    });

    test('uses the name when there is no extension', () => {
        expect(fileChip('Makefile').label).toBe('ma');
        expect(fileChip('.gitignore').label).toBe('gi');
    });
});

test('git letters take the design’s colours', () => {
    expect(gitColour('M')).toBe('var(--warning)');
    expect(gitColour('U')).toBe('var(--success)');
    expect(gitColour('D')).toBe('var(--destructive)');
    expect(gitColour(null)).toBeUndefined();
});

test('paths join from the Project’s folder and split into folders and a name', () => {
    expect(joinPath('', 'src')).toBe('src');
    expect(joinPath('src', 'main.rs')).toBe('src/main.rs');
    expect(splitFilePath('src/lib/a.ts')).toEqual({ folders: ['src', 'lib'], name: 'a.ts' });
    expect(splitFilePath('README.md')).toEqual({ folders: [], name: 'README.md' });
});

test('sizes read in bytes, KB or MB', () => {
    expect(formatSize(512)).toBe('512 B');
    expect(formatSize(4096)).toBe('4 KB');
    expect(formatSize(21 * 1024 * 1024)).toBe('21.0 MB');
});
