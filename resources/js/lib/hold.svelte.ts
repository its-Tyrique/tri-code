// The Hold Hints' state for the page: whether the keys are drawn now. Workspace.svelte feeds it the
// window's keys; `HoldFace.svelte` and the controls read `hold.shown`.

import { HoldClock, isAlone, isHoldModifier } from './holdHints';
import { isMac } from './shortcuts';

export const hold = $state({ shown: false });

const clock = new HoldClock((shown) => (hold.shown = shown));

/** A key went down: the modifier alone starts the clock; any other key makes this hold a chord. */
export function holdKeydown(event: KeyboardEvent): void {
    if (event.repeat) return;
    if (isAlone(event, isMac)) clock.down();
    else clock.chord();
}

/** A key came up: letting go of the modifier hides them. */
export function holdKeyup(event: KeyboardEvent): void {
    if (isHoldModifier(event, isMac)) clock.up();
}

/** The window lost focus: a modifier let go elsewhere never comes up here. */
export function holdBlur(): void {
    clock.up();
}
