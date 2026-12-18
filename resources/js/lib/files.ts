import { getJson, HttpError, sendJson } from '@/lib/http';

/** One entry of a folder in the Editor Window's tree. */
export interface Entry {
    name: string;
    isFolder: boolean;
    /** Git's letter for a changed file: M, A, D, R, C, U for one git doesn't track yet, or `!` for a conflict. */
    gitLetter: string | null;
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
    /** Its Stamp when read: a save carries it, so a file changed since isn't overwritten without asking. */
    stamp: string;
}

export function fetchFolder(windowId: number, path: string): Promise<FolderListing> {
    return getJson(`/windows/${windowId}/folders?path=${encodeURIComponent(path)}`, "Couldn't list the folder");
}

export function fetchFile(windowId: number, path: string): Promise<FileContent> {
    return getJson(`/windows/${windowId}/file?path=${encodeURIComponent(path)}`, "Couldn't read the file");
}

/**
 * Saves `contents` over the file. With its `stamp` the save is refused when the file changed on disk
 * since it was read (`isChangedOnDisk`); with null it overwrites. Answers the file's new Stamp.
 */
export async function saveFile(
    windowId: number,
    path: string,
    contents: string,
    stamp: string | null,
): Promise<string> {
    const saved = await sendJson<{ stamp: string }>(
        'PUT',
        `/windows/${windowId}/file`,
        { path, contents, stamp },
        "Couldn't save the file",
    );
    return saved.stamp;
}

/** Whether a save was refused because the file changed on disk since it was read. */
export function isChangedOnDisk(error: unknown): boolean {
    return error instanceof HttpError && error.status === 409;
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

/** The colour token git's letter is drawn in. */
export function gitColour(letter: string | null): string | undefined {
    switch (letter) {
        case 'M':
            return 'var(--warning)';
        case 'A':
        case 'U':
            return 'var(--success)';
        case 'D':
        case '!':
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

/** How a file indents, from its first indented line: `Tab`, or `Spaces: n`. */
export function indentOf(text: string): string {
    const line = text.split('\n').find((line) => /^[ \t]+\S/.test(line));
    if (line?.startsWith('\t')) return 'Tab';
    const width = line ? line.length - line.trimStart().length : 4;
    return `Spaces: ${width}`;
}
