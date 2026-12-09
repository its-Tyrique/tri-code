/** Where a Window goes on the Canvas, in pixels from its top left. */
export interface Rect {
    x: number;
    y: number;
    width: number;
    height: number;
}

/**
 * Tiles `count` Windows into a `width` × `height` Canvas, `gap` apart and `gap` in from every edge,
 * as the old app's master layout: one Window fills the Canvas; with more, the first takes `ratio`
 * of the width and the rest stack evenly beside it. One rect per Window, in tiling order.
 */
export function tile(count: number, ratio: number, width: number, height: number, gap: number): Rect[] {
    const areaWidth = Math.max(0, width - 2 * gap);
    const areaHeight = Math.max(0, height - 2 * gap);
    const rect = (x: number, y: number, rectWidth: number, rectHeight: number): Rect => ({
        x: Math.round(x),
        y: Math.round(y),
        width: Math.round(rectWidth),
        height: Math.round(rectHeight),
    });

    if (count <= 0) return [];
    if (count === 1) return [rect(gap, gap, areaWidth, areaHeight)];

    const mainWidth = (areaWidth - gap) * ratio;
    const stackCount = count - 1;
    const stackHeight = (areaHeight - gap * (stackCount - 1)) / stackCount;
    const stack = Array.from({ length: stackCount }, (_, index) =>
        rect(gap + mainWidth + gap, gap + index * (stackHeight + gap), areaWidth - mainWidth - gap, stackHeight),
    );

    return [rect(gap, gap, mainWidth, areaHeight), ...stack];
}
