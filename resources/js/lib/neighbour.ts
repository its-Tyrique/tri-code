/** A Window's place on the Canvas, in px. */
export interface Rect {
    x: number;
    y: number;
    w: number;
    h: number;
}

export type Direction = 'left' | 'right' | 'up' | 'down';

const steps: Record<Direction, [dx: number, dy: number]> = {
    left: [-1, 0],
    right: [1, 0],
    up: [0, -1],
    down: [0, 1],
};

/**
 * The Window a focus key moves to from `from`, or -1 when there is none that way. Ported from the
 * old app's `neighbour()`: only a Window sharing an edge counts (overlapping on Y for left/right, on X
 * for up/down), and the nearest wins, sideways distance counting double.
 */
export function neighbour(rects: Rect[], from: number, direction: Direction): number {
    const origin = rects[from];
    if (!origin) return rects.length > 0 ? 0 : -1;

    const [dx, dy] = steps[direction];
    const cx = origin.x + origin.w / 2;
    const cy = origin.y + origin.h / 2;
    let best = -1;
    let bestScore = Infinity;

    rects.forEach((other, index) => {
        if (index === from || other.w <= 0 || other.h <= 0) return;

        const overlapX = Math.min(origin.x + origin.w, other.x + other.w) - Math.max(origin.x, other.x);
        const overlapY = Math.min(origin.y + origin.h, other.y + other.h) - Math.max(origin.y, other.y);
        if (dx !== 0 && overlapY <= 0) return;
        if (dy !== 0 && overlapX <= 0) return;

        const vx = other.x + other.w / 2 - cx;
        const vy = other.y + other.h / 2 - cy;
        const along = vx * dx + vy * dy;
        const across = Math.abs(dx !== 0 ? vy : vx);
        if (along <= 1) return;

        const score = along + across * 2;
        if (score < bestScore) {
            bestScore = score;
            best = index;
        }
    });

    return best;
}
