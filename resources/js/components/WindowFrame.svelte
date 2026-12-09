<script lang="ts">
    import Terminal from '@/components/Terminal.svelte';
    import { shortcutFor, shortcutLabel } from '@/lib/shortcuts';
    import { closeWindow, focusWindow } from '@/lib/windows';
    import type { Rect } from '@/lib/tile';
    import type { Window } from '@/types/workspace';
    import { SquareTerminal, X } from '@lucide/svelte';

    interface Props {
        window: Window;
        rect: Rect;
        isFocused: boolean;
        /** False while the Canvas resizes, so Windows follow it instead of trailing behind. */
        isTiling: boolean;
    }

    let { window, rect, isFocused, isTiling }: Props = $props();

    function onPointerDown(event: PointerEvent) {
        if (isFocused || (event.target as Element).closest('[data-close-window]')) return;
        focusWindow(window.id);
    }
</script>

<section
    class="window-fade absolute flex flex-col overflow-hidden rounded-md border bg-background {isFocused
        ? 'border-primary shadow-[0_0_0_1px_var(--primary)]'
        : 'border-border'}"
    class:window-tiling={isTiling}
    style:left="{rect.x}px"
    style:top="{rect.y}px"
    style:width="{rect.width}px"
    style:height="{rect.height}px"
    onpointerdowncapture={onPointerDown}
>
    <header class="flex h-7 shrink-0 items-center gap-1.75 border-b border-border bg-card pr-1 pl-2.5 text-xs">
        <SquareTerminal size={14} class="shrink-0 text-muted-foreground" />
        <span class="min-w-0 grow truncate">{window.label ?? window.command}</span>
        <button
            type="button"
            data-close-window
            class="grid size-5.5 shrink-0 place-items-center rounded text-muted-foreground transition-colors duration-100 hover:bg-accent hover:text-foreground"
            title="Close window ({shortcutLabel(shortcutFor('closeWindow'))})"
            aria-label="Close window"
            onclick={() => closeWindow(window.id)}
        >
            <X size={14} />
        </button>
    </header>
    <div class="min-h-0 grow">
        <Terminal windowId={window.id} {isFocused} />
    </div>
</section>
