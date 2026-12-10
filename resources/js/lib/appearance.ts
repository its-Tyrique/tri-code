import { router } from '@inertiajs/svelte';

// Each change is a visit, as in windows.ts: the page keeps its Terminals across it.
const visit = { preserveScroll: true, preserveState: true };

/** Sets the Project's colour: its avatar's, and the primary colour while it is open. */
export function setProjectColour(projectId: number, color: string) {
    router.patch(`/projects/${projectId}`, { color }, visit);
}

/** Sets the logo the sidebar shows: a file in the Project's folder, or null for the Auto icon. */
export function setLogo(projectId: number, logo: string | null) {
    router.patch(`/projects/${projectId}`, { logo }, visit);
}

/** Sets the Backdrop behind the Project's Windows: a preset id. */
export function setBackdrop(projectId: number, background: string) {
    router.patch(`/projects/${projectId}`, { background }, visit);
}

/** Sets how much of the Backdrop shows through the Windows, 0 to `appearance.percentMax`. */
export function setTransparency(projectId: number, transparency: number) {
    router.patch(`/projects/${projectId}`, { transparency }, visit);
}

/** Sets whether the Windows blur what is behind them. */
export function setFrosted(projectId: number, frosted: boolean) {
    router.patch(`/projects/${projectId}`, { frosted }, visit);
}

/** Sets whether the sidebar and bars are transparent too, at the Windows' value. */
export function setTransparentBars(projectId: number, transparentBars: boolean) {
    router.patch(`/projects/${projectId}`, { transparentBars }, visit);
}

/** Sets how far the canvas colour covers the Backdrop, 0 to `appearance.percentMax`. */
export function setDim(projectId: number, dim: number) {
    router.patch(`/projects/${projectId}`, { dim }, visit);
}
