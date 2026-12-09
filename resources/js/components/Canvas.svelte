<script lang="ts">
    import Shortcut from '@/components/Shortcut.svelte';
    import WindowFrame from '@/components/WindowFrame.svelte';
    import { neighbour, type Direction } from '@/lib/neighbour';
    import { shortcutFor, workspaceAction } from '@/lib/shortcuts';
    import { tile } from '@/lib/tile';
    import type { Window } from '@/types/workspace';

    interface Props {
        /** The open Project's Windows on its active workspace, in tiling order. */
        windows: Window[];
        focusedWindowId: number | null;
        /** The open Project's active workspace, 0 to 3. */
        workspace: number;
    }

    let { windows, focusedWindowId, workspace }: Props = $props();

    // DESIGN.md › Size and space: Windows 12px apart and in from the edges; the main one 0.55 wide.
    const gap = 12;
    const ratio = 0.55;

    let width = $state(0);
    let height = $state(0);
    let isResizing = $state(true);
    let rects = $derived(tile(windows.length, ratio, width, height, gap));

    /** The Window beside the focused one that way, as laid out now, or null when there is none. */
    export function neighbourOf(direction: Direction): number | null {
        const from = windows.findIndex((window) => window.id === focusedWindowId);
        return windows[neighbour(rects, from, direction)]?.id ?? null;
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
    <!-- Keyed by id, so focusing or closing a Window never reattaches another's Terminal. -->
    {#each windows as window, index (window.id)}
        {#if rects[index]}
            <WindowFrame
                {window}
                rect={rects[index]}
                isFocused={window.id === focusedWindowId}
                isTiling={!isResizing}
            />
        {/if}
    {:else}
        <div class="grid h-full place-items-center text-muted-foreground">
            <div class="flex flex-col items-center gap-1.5">
                <p class="font-semibold text-foreground">Workspace {workspace + 1} is empty</p>
                <p class="flex items-center gap-1.5">
                    Open a window with <Shortcut keys={shortcutFor('newWindow')} />, or send one here with
                    <Shortcut keys={shortcutFor(workspaceAction('sendToWorkspace', workspace))} />
                </p>
            </div>
        </div>
    {/each}
</main>
