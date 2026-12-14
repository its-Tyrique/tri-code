<script lang="ts">
    import Backdrop from '@/components/Backdrop.svelte';
    import Shortcut from '@/components/Shortcut.svelte';
    import { hold } from '@/lib/hold.svelte';
    import WindowFrame from '@/components/WindowFrame.svelte';
    import { neighbour, type Direction } from '@/lib/neighbour';
    import { type KeyAction, shortcutFor, workspaceAction } from '@/lib/shortcuts';
    import { onCanvas } from '@/lib/canvasWindows';
    import { tile } from '@/lib/tile';
    import type { Window } from '@/types/workspace';

    interface Props {
        /** The open Project's Windows on its active workspace, in tiling order. */
        windows: Window[];
        focusedWindowId: number | null;
        /** The open Project's active workspace, 0 to 3. */
        workspace: number;
        /** The open Project's Backdrop, its colour and its Dim. */
        background: string;
        accent: string;
        dim: number;
        /** The px between Windows, from the Settings. */
        gap: number;
        /** How much of the Backdrop shows through the Windows, 0 to `appearance.percentMax`; and whether they blur it. */
        transparency: number;
        frosted: boolean;
        /** The terminals' font, or null for the default. */
        codeFont: string | null;
    }

    let { windows, focusedWindowId, workspace, background, accent, dim, gap, transparency, frosted, codeFont }: Props =
        $props();

    // DESIGN.md › Size and space: Windows the Gap apart and in from the edges; the main one 0.55 wide.
    const ratio = 0.55;

    let width = $state(0);
    let height = $state(0);
    let isResizing = $state(true);
    // Minimised Windows are off the Canvas; a focused Maximised one fills it alone.
    let shown = $derived(onCanvas(windows, focusedWindowId));
    let rects = $derived(tile(shown.length, ratio, width, height, gap));

    /** The Window beside the focused one that way, as laid out now, or null when there is none. */
    const focusActions: [KeyAction, Direction][] = [
        ['focusLeft', 'left'],
        ['focusDown', 'down'],
        ['focusUp', 'up'],
        ['focusRight', 'right'],
    ];

    /** The focus key that lands on this Window from the focused one, if any. */
    function jumpKey(id: number): string | undefined {
        if (id === focusedWindowId) return undefined;
        const found = focusActions.find(([, direction]) => neighbourOf(direction) === id);
        return found ? shortcutFor(found[0]) : undefined;
    }

    export function neighbourOf(direction: Direction): number | null {
        const from = shown.findIndex((window) => window.id === focusedWindowId);
        return shown[neighbour(rects, from, direction)]?.id ?? null;
    }

    function measure(canvas: HTMLElement) {
        let settle: ReturnType<typeof setTimeout> | undefined;
        const observer = new ResizeObserver(([entry]) => {
            width = entry.contentRect.width;
            height = entry.contentRect.height;
            // Windows snap to a new Canvas size, and animate again once it settles.
            isResizing = true;
            clearTimeout(settle);
            settle = setTimeout(() => (isResizing = false), 150);
        });
        observer.observe(canvas);

        return () => {
            clearTimeout(settle);
            observer.disconnect();
        };
    }
</script>

<main class="relative min-h-0 grow overflow-hidden bg-canvas" {@attach measure}>
    <Backdrop {background} {accent} {dim} />
    <!-- Keyed by id, so focusing or closing a Window never reattaches another's Terminal. -->
    {#each shown as window, index (window.id)}
        {#if rects[index]}
            <WindowFrame
                {window}
                rect={rects[index]}
                isFocused={window.id === focusedWindowId}
                isTiling={!isResizing}
                {transparency}
                {frosted}
                {codeFont}
            />
            {@const jump = hold.shown ? jumpKey(window.id) : undefined}
            {#if jump}
                <!-- Hold Hints: the window a focus key lands on carries that key, large. -->
                <div
                    class="pointer-events-none absolute z-10 grid place-items-center"
                    style:left="{rects[index].x}px"
                    style:top="{rects[index].y}px"
                    style:width="{rects[index].width}px"
                    style:height="{rects[index].height}px"
                >
                    <Shortcut keys={jump} held big />
                </div>
            {/if}
        {/if}
    {:else}
        <div class="grid h-full place-items-center text-muted-foreground">
            <div class="flex flex-col items-center gap-1.5">
                {#if windows.length > 0}
                    <p class="font-semibold text-foreground">
                        {windows.length === 1 ? 'The window here is' : `All ${windows.length} windows here are`} minimised
                    </p>
                    <p class="flex items-center gap-1.5">
                        <Shortcut keys={shortcutFor('restoreWindow')} /> brings back the last one
                    </p>
                {:else}
                    <p class="font-semibold text-foreground">Workspace {workspace + 1} is empty</p>
                    <p class="flex items-center gap-1.5">
                        Open a window with <Shortcut keys={shortcutFor('newWindow')} />, or send one here with
                        <Shortcut keys={shortcutFor(workspaceAction('sendToWorkspace', workspace))} />
                    </p>
                {/if}
            </div>
        </div>
    {/each}
</main>
