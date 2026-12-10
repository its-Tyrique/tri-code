/** A tint of the Project's colour at `percent`, over whatever it is drawn on. */
const tint = (accent: string, percent: number) => `color-mix(in srgb, ${accent} ${percent}%, transparent)`;

/**
 * The Backdrop presets, drawn as the old app drew them (`BACKGROUNDS` on `main`). Each takes the
 * Project's colour and draws from the theme's canvas and dusk colours, so both themes follow.
 * The ids are the ones `BACKDROPS` in `src/models/project.rs` accepts.
 */
export const BACKDROPS = [
    { id: 'none', name: 'None', css: () => 'var(--canvas)' },
    {
        id: 'aurora',
        name: 'Aurora',
        css: (accent: string) =>
            `radial-gradient(60% 80% at 12% 8%, ${tint(accent, 48)}, transparent 70%), radial-gradient(50% 70% at 92% 95%, ${tint(accent, 32)}, transparent 70%), var(--canvas)`,
    },
    {
        id: 'blueprint',
        name: 'Blueprint',
        css: (accent: string) =>
            `linear-gradient(${tint(accent, 13)} 1px, transparent 1px) 0 0 / 32px 32px, linear-gradient(90deg, ${tint(accent, 13)} 1px, transparent 1px) 0 0 / 32px 32px, radial-gradient(80% 80% at 50% 0%, ${tint(accent, 12)}, transparent), var(--canvas)`,
    },
    {
        id: 'rings',
        name: 'Rings',
        css: (accent: string) =>
            `repeating-radial-gradient(circle at 78% 115%, transparent 0 26px, ${tint(accent, 22)} 26px 27px), var(--canvas)`,
    },
    {
        id: 'dusk',
        name: 'Dusk',
        css: () =>
            'linear-gradient(185deg, var(--dusk-a) 0%, var(--dusk-b) 40%, var(--dusk-c) 72%, var(--dusk-d) 100%)',
    },
] as const;

/** The CSS `background` for a Backdrop preset; an unknown id draws the plain canvas. */
export function backdropCss(id: string, accent: string): string {
    const preset = BACKDROPS.find((backdrop) => backdrop.id === id) ?? BACKDROPS[0];
    return preset.css(accent);
}
