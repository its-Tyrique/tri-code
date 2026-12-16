import { expect, test } from 'bun:test';
import { formatSize, gitColour, indentOf, joinPath, splitFilePath } from './files';

test('git letters take the design’s colours', () => {
    expect(gitColour('M')).toBe('var(--warning)');
    expect(gitColour('U')).toBe('var(--success)');
    expect(gitColour('D')).toBe('var(--destructive)');
    expect(gitColour('!')).toBe('var(--destructive)');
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

test('the indent is read from the first indented line', () => {
    expect(indentOf('fn a() {\n    b();\n}')).toBe('Spaces: 4');
    expect(indentOf('<a>\n  <b/>\n</a>')).toBe('Spaces: 2');
    expect(indentOf('func a() {\n\tb()\n}')).toBe('Tab');
    expect(indentOf('flat')).toBe('Spaces: 4');
});
