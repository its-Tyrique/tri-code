/**
 * The inline style a surface takes at a Transparency: its colour mixed toward clear, and blurred when
 * frosted. Empty while opaque, so the surface's own class colour shows, as it always did.
 */
export function surfaceStyle(token: 'background' | 'card' | 'sidebar', transparency: number, frosted: boolean): string {
    if (transparency <= 0) return '';
    const parts = [`background: color-mix(in srgb, var(--${token}) ${100 - transparency}%, transparent)`];
    if (frosted) parts.push('backdrop-filter: blur(12px)');
    return parts.join('; ');
}
