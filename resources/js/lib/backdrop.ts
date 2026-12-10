/** A tint of the Project's colour at `percent`, over whatever it is drawn on. */
const tint = (accent: string, percent: number) => `color-mix(in srgb, ${accent} ${percent}%, transparent)`;

/**
 * How each Backdrop preset is drawn, as the old app drew them (`BACKGROUNDS` on `main`), by the ids
 * the server offers in `appearance.backdrops`. Each takes the Project's colour and draws from the
 * theme's canvas and dusk colours, so both themes follow.
 */
const PRESETS: Record<string, (accent: string) => string> = {
    none: () => 'var(--canvas)',
    aurora: (accent) =>
        `radial-gradient(60% 80% at 12% 8%, ${tint(accent, 48)}, transparent 70%), radial-gradient(50% 70% at 92% 95%, ${tint(accent, 32)}, transparent 70%), var(--canvas)`,
    blueprint: (accent) =>
        `linear-gradient(${tint(accent, 13)} 1px, transparent 1px) 0 0 / 32px 32px, linear-gradient(90deg, ${tint(accent, 13)} 1px, transparent 1px) 0 0 / 32px 32px, radial-gradient(80% 80% at 50% 0%, ${tint(accent, 12)}, transparent), var(--canvas)`,
    rings: (accent) =>
        `repeating-radial-gradient(circle at 78% 115%, transparent 0 26px, ${tint(accent, 22)} 26px 27px), var(--canvas)`,
    dusk: () => 'linear-gradient(185deg, var(--dusk-a) 0%, var(--dusk-b) 40%, var(--dusk-c) 72%, var(--dusk-d) 100%)',
};

/** The CSS `background` for a Backdrop preset; an unknown id draws the plain canvas. */
export function backdropCss(id: string, accent: string): string {
    const draw = PRESETS[id] ?? PRESETS.none;
    return draw(accent);
}
