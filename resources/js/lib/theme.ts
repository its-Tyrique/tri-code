/** The Themes the app offers, as `THEMES` in `src/models/settings.rs`. Dark is the default. */
export const THEMES = [
    { id: 'dark', name: 'Dark' },
    { id: 'light', name: 'Light' },
] as const;

/** The largest gap between Windows, in px (`GAP_MAX` in `src/models/settings.rs`). */
export const GAP_MAX = 64;

/** A gap the server takes: a whole px from 0 to 64. An empty or non-number field keeps the gap it had. */
export function clampGap(value: number, current: number): number {
    if (!Number.isFinite(value)) return current;
    return Math.min(GAP_MAX, Math.max(0, Math.round(value)));
}

/** Puts the Theme on the page. The light colours hang off `data-theme='light'`; dark is the default. */
export function applyTheme(theme: string): void {
    if (theme === 'light') document.documentElement.dataset.theme = 'light';
    else delete document.documentElement.dataset.theme;
}
