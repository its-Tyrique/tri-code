// Stepping between Projects with the Hotkey Modifier and [ or ], as main has it: in the sidebar's
// order, going round. During a hold, the rows either side of the open Project carry those keys.

/** The Project `by` rows from the open one (-1 back, 1 on), going round; none with no Projects. */
export function stepFrom(ids: number[], openId: number | null, by: -1 | 1): number | undefined {
    if (ids.length === 0) return undefined;
    const at = ids.indexOf(openId ?? -1);
    if (at < 0) return ids[by === 1 ? 0 : ids.length - 1];
    return ids[(at + by + ids.length) % ids.length];
}

/** Which step lands on Project `id` from the open one: 'previous', 'next', or none. */
export function stepTo(ids: number[], openId: number | null, id: number): 'previous' | 'next' | undefined {
    if (id === openId || !ids.includes(openId ?? -1)) return undefined;
    if (stepFrom(ids, openId, 1) === id) return 'next';
    if (stepFrom(ids, openId, -1) === id) return 'previous';
    return undefined;
}
