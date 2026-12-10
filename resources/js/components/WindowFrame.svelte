<script lang="ts">
    import CommandIcon from '@/components/CommandIcon.svelte';
    import GitView from '@/components/GitView.svelte';
    import Terminal from '@/components/Terminal.svelte';
    import { shortcutFor, shortcutLabel } from '@/lib/shortcuts';
    import { surfaceStyle } from '@/lib/transparency';
    import { closeWindow, focusWindow } from '@/lib/windows';
    import type { Rect } from '@/lib/tile';
    import type { Command, Window } from '@/types/workspace';
    import { usePage } from '@inertiajs/svelte';
    import { X } from '@lucide/svelte';

    interface Props {
        window: Window;
        rect: Rect;
        isFocused: boolean;
        /** False while the Canvas resizes, so Windows follow it instead of trailing behind. */
        isTiling: boolean;
        /** How much of the Backdrop shows through, 0 to 85 percent; and whether it's frosted. */
        transparency: number;
        frosted: boolean;
        /** The terminals' font, or null for the default. */
        codeFont: string | null;
    }

    let { window, rect, isFocused, isTiling, transparency, frosted, codeFont }: Props = $props();

    // The Commands are shared props, so every Window reads them without the Canvas passing them down.
    const page = usePage<{ commands: Command[] }>();
    let command = $derived(page.props.commands.find((command) => command.id === window.command));

    function onPointerDown(event: PointerEvent) {
        if (isFocused || (event.target as Element).closest('[data-close-window]')) return;
        focusWindow(window.id);
    }
</script>

<section
    class="window-fade absolute flex flex-col overflow-hidden rounded-md border {transparency > 0
        ? ''
        : 'bg-background'} {isFocused ? 'border-primary shadow-[0_0_0_1px_var(--primary)]' : 'border-border'}"
    class:window-tiling={isTiling}
    style:left="{rect.x}px"
    style:top="{rect.y}px"
    style:width="{rect.width}px"
    style:height="{rect.height}px"
    style:background={transparency > 0
        ? `color-mix(in srgb, var(--background) ${100 - transparency}%, transparent)`
        : undefined}
    style:backdrop-filter={transparency > 0 && frosted ? 'blur(12px)' : undefined}
    onpointerdowncapture={onPointerDown}
>
    <header
        class="flex h-7 shrink-0 items-center gap-1.75 border-b border-border bg-card pr-1 pl-2.5 text-xs"
        style={surfaceStyle('card', transparency, false)}
    >
        <CommandIcon icon={command?.icon ?? 'SquareTerminal'} class="shrink-0 text-muted-foreground" />
        <span class="min-w-0 grow truncate">
            {window.label ?? (window.kind === 'git' ? 'Git' : (command?.name ?? window.command))}
        </span>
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
        {#if window.kind === 'git'}
            <GitView windowId={window.id} />
        {:else}
            <Terminal windowId={window.id} {isFocused} transparent={transparency > 0} {codeFont} />
        {/if}
    </div>
</section>
