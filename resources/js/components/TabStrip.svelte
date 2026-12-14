<script lang="ts">
    import CommandIcon from '@/components/CommandIcon.svelte';
    import HoldFace from '@/components/HoldFace.svelte';
    import { minimizedLast } from '@/lib/canvasWindows';
    import { shortcutFor } from '@/lib/shortcuts';
    import { windowTitle } from '@/lib/windowKinds';
    import { closeWindow, focusWindow } from '@/lib/windows';
    import type { Command, Window } from '@/types/workspace';

    interface Props {
        /** The active workspace's Windows, in tiling order, Minimised ones among them. */
        windows: Window[];
        focusedWindowId: number | null;
        commands: Command[];
    }

    let { windows, focusedWindowId, commands }: Props = $props();

    let lastMinimized = $derived(minimizedLast(windows));

    function tip(window: Window, name: string): string {
        return [name, window.minimizedAt ? 'minimised, click to bring back' : '', 'middle-click to close']
            .filter(Boolean)
            .join(' · ');
    }
</script>

<!-- As main has it: "go to an open window". A tab only focuses a Window that exists, bringing back a
     Minimised one; nothing is created or moved by clicking one. -->
<div
    class="flex min-w-0 self-stretch overflow-x-auto [scrollbar-width:none]"
    role="group"
    aria-label="Windows on this workspace"
>
    {#each windows as window (window.id)}
        {@const title = windowTitle(window, commands)}
        {@const isFocused = window.minimizedAt === null && window.id === focusedWindowId}
        <button
            type="button"
            class="flex shrink-0 items-center gap-1.5 px-2.5 whitespace-nowrap transition-colors duration-100 hover:bg-accent hover:text-foreground {isFocused
                ? 'text-foreground shadow-[inset_0_-2px_var(--primary)]'
                : 'text-muted-foreground'}"
            class:italic={window.minimizedAt !== null}
            class:opacity-50={window.minimizedAt !== null}
            class:hover:opacity-100={window.minimizedAt !== null}
            aria-pressed={isFocused}
            title={tip(window, title.name)}
            onclick={() => !isFocused && focusWindow(window.id)}
            onmousedown={(event) => event.button === 1 && event.preventDefault()}
            onauxclick={(event) => {
                if (event.button !== 1) return;
                event.preventDefault();
                closeWindow(window.id);
            }}
        >
            <HoldFace keys={shortcutFor('restoreWindow')} when={lastMinimized?.id === window.id}>
                <CommandIcon icon={title.icon} size={13} />
            </HoldFace>
            {title.name}
        </button>
    {/each}
</div>
