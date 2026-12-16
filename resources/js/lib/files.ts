import { getJson } from '@/lib/http';

/** One entry of a folder in the Editor Window's tree. */
export interface Entry {
    name: string;
    isFolder: boolean;
    /** Git's letter for a changed file: M, A, D, R, C, or U for one git doesn't track yet. */
    git: string | null;
    /** A folder with a changed file somewhere inside it. */
    hasChanges: boolean;
    isIgnored: boolean;
}

export interface FolderListing {
    /** Relative to the Project's folder; `''` is the Project's folder. */
    path: string;
    entries: Entry[];
}

/** A file as the Editor Window shows it: its text, or why it has none. */
export interface FileContent {
    path: string;
    size: number;
    text: string | null;
    isBinary: boolean;
    isTooLarge: boolean;
    isReadOnly: boolean;
}

export function fetchFolder(windowId: number, path: string): Promise<FolderListing> {
    return getJson(`/windows/${windowId}/folders?path=${encodeURIComponent(path)}`, "Couldn't list the folder");
}

export function fetchFile(windowId: number, path: string): Promise<FileContent> {
    return getJson(`/windows/${windowId}/file?path=${encodeURIComponent(path)}`, "Couldn't read the file");
}

/** `child` inside the folder at `folder`, both relative to the Project's folder. */
export function joinPath(folder: string, child: string): string {
    return folder === '' ? child : `${folder}/${child}`;
}

/** A path's folders, then its name: `src/lib/a.ts` is `['src', 'lib']` and `a.ts`. */
export function splitFilePath(path: string): { folders: string[]; name: string } {
    const parts = path.split('/');
    const name = parts.pop() ?? '';
    return { folders: parts, name };
}

/** The colour a file-type chip is drawn in, by extension: a token, or #ff9e64 (a Project colour, as DESIGN.md's numbers); muted for any other. */
const chipColours: Record<string, string> = {
    rs: '#ff9e64',
    svelte: '#ff9e64',
    ts: 'var(--primary)',
    tsx: 'var(--primary)',
    js: 'var(--warning)',
    jsx: 'var(--warning)',
    json: 'var(--warning)',
    md: 'var(--aqua)',
    toml: 'var(--success)',
    yaml: 'var(--success)',
    yml: 'var(--success)',
    css: 'var(--violet)',
    html: 'var(--destructive)',
    php: 'var(--violet)',
    py: 'var(--primary)',
    go: 'var(--aqua)',
    sh: 'var(--success)',
};

/** A file's chip: its extension's first two letters (its name's, with none) and the colour to draw them in. */
export function fileChip(name: string): { label: string; colour: string } {
    const dot = name.lastIndexOf('.');
    const extension = dot > 0 ? name.slice(dot + 1).toLowerCase() : '';
    const label = (extension || name.replace(/^\./, '').toLowerCase()).slice(0, 2);
    return { label, colour: chipColours[extension] ?? 'var(--muted-foreground)' };
}

/** The colour token git's letter is drawn in. */
export function gitColour(letter: string | null): string | undefined {
    switch (letter) {
        case 'M':
            return 'var(--warning)';
        case 'A':
        case 'U':
            return 'var(--success)';
        case 'D':
            return 'var(--destructive)';
        case 'R':
        case 'C':
            return 'var(--violet)';
        default:
            return undefined;
    }
}

/** A size for people: bytes, KB or MB. */
export function formatSize(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
    return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}
