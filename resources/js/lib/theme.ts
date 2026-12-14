/** A gap the server takes: a whole px from 0 to `max`. An empty or non-number field keeps the gap it had. */
export function clampGap(value: number, current: number, max: number): number {
    if (!Number.isFinite(value)) return current;
    return Math.min(max, Math.max(0, Math.round(value)));
}

/** Puts the Theme on the page. The light colours hang off `data-theme='light'`; dark is the default. */
export function applyTheme(theme: string): void {
    if (theme === 'light') document.documentElement.dataset.theme = 'light';
    else delete document.documentElement.dataset.theme;
}

/** The app's text font, when the Settings name none (DESIGN.md › Type). */
export const DEFAULT_SANS = '"Inter Variable", system-ui, "Segoe UI", sans-serif';

/** The terminals' font, when the Settings name none (DESIGN.md › The terminal). */
export const TERMINAL_FONT = '"JetBrains Mono Variable", "JetBrains Mono", Menlo, Consolas, monospace';

/** A font the Settings name first, then the default stack behind it; the default when none is named. */
export function fontStack(name: string | null, fallback: string): string {
    return name ? `"${name}", ${fallback}` : fallback;
}

/** Puts the interface font on the page; with none named, the page keeps the stylesheet's own font. */
export function applyInterfaceFont(name: string | null): void {
    document.body.style.fontFamily = name ? fontStack(name, DEFAULT_SANS) : '';
}
