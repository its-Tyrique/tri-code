import { router } from '@inertiajs/svelte';

// Each change is a visit, as in windows.ts: the page keeps its state across it.
const visit = { preserveScroll: true, preserveState: true };

/** Sets the Theme: `dark` or `light` (see THEMES). */
export function setTheme(theme: string) {
    router.patch('/settings', { theme }, visit);
}

/** Sets the px between Windows on the Canvas, 0 to 64. */
export function setGap(gap: number) {
    router.patch('/settings', { gap }, visit);
}
