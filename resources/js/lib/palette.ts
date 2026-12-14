// The Command Palette, as main has it: one box that runs any command by name. The empty box lists
// recent picks, then every command by group; typing fuzzy-matches the titles (and, failing that, the
// muted hint), best first. Main's Go to File comes with an editor window to open files in.

export interface PaletteCommand {
    /** Stable across openings, so recent picks are remembered. */
    id: string;
    title: string;
    group: string;
    /** The chord that also runs it, as written in code. */
    shortcut?: string;
    /** Muted text after the title: a project's path, a workspace. */
    hint?: string;
    run: () => void;
}

export interface Match {
    score: number;
    /** Where the query's letters landed in the text, for highlighting. */
    indexes: number[];
}

export interface Section {
    head: string;
    rows: { command: PaletteCommand; match?: Match }[];
}

const MAX_RECENT = 5;
const MAX_MATCHES = 40;

/** The query's letters in order in `text`. Runs and word starts score higher; shorter text wins ties. */
export function fuzzy(query: string, text: string): Match | null {
    const wanted = query.toLowerCase().replace(/\s+/g, '');
    const lower = text.toLowerCase();
    const indexes: number[] = [];
    let from = 0;
    let score = 0;
    let previous = -2;
    for (const letter of wanted) {
        const at = lower.indexOf(letter, from);
        if (at < 0) return null;
        const isWordStart = at === 0 || '/._- '.includes(text[at - 1]);
        score += 1 + (at === previous + 1 ? 5 : 0) + (isWordStart ? 3 : 0);
        indexes.push(at);
        previous = at;
        from = at + 1;
    }
    return { score: score - text.length * 0.05, indexes };
}

/** What the box lists for `query`: recent picks and then every group when empty, else the best matches. */
export function search(commands: PaletteCommand[], query: string, recent: string[]): Section[] {
    if (query.trim() === '') {
        const recentRows = recent
            .map((id) => commands.find((command) => command.id === id))
            .filter((command): command is PaletteCommand => command !== undefined)
            .slice(0, MAX_RECENT)
            .map((command) => ({ command }));
        const groups = new Map<string, Section>();
        for (const command of commands) {
            const section = groups.get(command.group) ?? { head: command.group, rows: [] };
            section.rows.push({ command });
            groups.set(command.group, section);
        }
        return [...(recentRows.length > 0 ? [{ head: 'Recent', rows: recentRows }] : []), ...groups.values()];
    }

    const rows = commands
        .map((command) => {
            const match = fuzzy(query, command.title);
            if (match) return { command, match };
            // A hint match ranks below every title match, and highlights nothing in the title...
            const hinted = command.hint ? fuzzy(query, command.hint) : null;
            return hinted ? { command, match: { score: hinted.score - 1000, indexes: [] } } : null;
        })
        .filter((row) => row !== null)
        .sort((a, b) => b.match.score - a.match.score)
        .slice(0, MAX_MATCHES);
    return rows.length > 0 ? [{ head: '', rows }] : [];
}

/** Recent picks, newest first, with `id` moved to the front. */
export function remember(recent: string[], id: string): string[] {
    return [id, ...recent.filter((other) => other !== id)].slice(0, MAX_RECENT);
}
