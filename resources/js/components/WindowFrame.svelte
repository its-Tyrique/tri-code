<script lang="ts">
    import CommandIcon from '@/components/CommandIcon.svelte';
    import EditorView from '@/components/EditorView.svelte';
    import GitView from '@/components/GitView.svelte';
    import HoldFace from '@/components/HoldFace.svelte';
    import Terminal from '@/components/Terminal.svelte';
    import { shortcutFor, shortcutLabel } from '@/lib/shortcuts';
    import { surfaceStyle } from '@/lib/transparency';
    import { windowTitle } from '@/lib/windowKinds';
    import { closeWindow, focusWindow, maximizeWindow, minimizeWindow } from '@/lib/windows';
    import type { Rect } from '@/lib/tile';
    import type { Command, Environment, Window } from '@/types/workspace';
    import { usePage } from '@inertiajs/svelte';
    import { Copy, Minus, Square, X } from '@lucide/svelte';

    interface Props {
        window: Window;
        rect: Rect;
        isFocused: boolean;
        /** False while the Canvas resizes, so Windows follow it instead of trailing behind. */
        isTiling: boolean;
        /** How much of the Backdrop shows through, 0 to `appearance.percentMax`; and whether it's frosted. */
        transparency: number;
        frosted: boolean;
        /** The terminals' font, or null for the default. */
        codeFont: string | null;
    }

    let { window, rect, isFocused, isTiling, transparency, frosted, codeFont }: Props = $props();

    // The Commands are shared props, so every Window reads them without the Canvas passing them down.
    const page = usePage<{ commands: Command[]; environments: Environment[] }>();
    let title = $derived(windowTitle(window, page.props.commands));
    let projectName = $derived(
        page.props.environments
            .flatMap((environment) => environment.projects)
            .find((project) => project.id === window.projectId)?.name ?? '',
    );

    const control =
        'grid size-5.5 shrink-0 place-items-center rounded text-muted-foreground transition-colors duration-100 hover:bg-accent hover:text-foreground';

    function onPointerDown(event: PointerEvent) {
        if (isFocused || (event.target as Element).closest('[data-window-control]')) return;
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
    style={surfaceStyle('background', transparency, frosted)}
    onpointerdowncapture={onPointerDown}
    data-window-id={window.id}
>
    <header
        class="flex h-7 shrink-0 items-center gap-1.75 border-b border-border bg-card pr-1 pl-2.5 text-xs"
        style={surfaceStyle('card', transparency, false)}
    >
        <CommandIcon icon={title.icon} class="shrink-0 text-muted-foreground" />
        <span class="min-w-0 grow truncate">{title.name}</span>
        <button
            type="button"
            data-window-control
            class={control}
            title="Minimise ({shortcutLabel(shortcutFor('minimizeWindow'))})"
            aria-label="Minimise window"
            onclick={() => minimizeWindow(window.id)}
        >
            <HoldFace keys={shortcutFor('minimizeWindow')} when={isFocused}><Minus size={14} /></HoldFace>
        </button>
        <button
            type="button"
            data-window-control
            class={control}
            title="{window.isMaximized && isFocused ? 'Restore' : 'Maximise'} ({shortcutLabel(
                shortcutFor('maximizeWindow'),
            )})"
            aria-label={window.isMaximized && isFocused ? 'Restore window' : 'Maximise window'}
            aria-pressed={window.isMaximized && isFocused}
            onclick={() => maximizeWindow(window.id, !(window.isMaximized && isFocused))}
        >
            <HoldFace keys={shortcutFor('maximizeWindow')} when={isFocused}>
                {#if window.isMaximized && isFocused}<Copy size={12} />{:else}<Square size={12} />{/if}
            </HoldFace>
        </button>
        <button
            type="button"
            data-window-control
            class={control}
            title="Close window ({shortcutLabel(shortcutFor('closeWindow'))})"
            aria-label="Close window"
            onclick={() => closeWindow(window.id)}
        >
            <HoldFace keys={shortcutFor('closeWindow')} when={isFocused}><X size={14} /></HoldFace>
        </button>
    </header>
    <div class="min-h-0 grow">
        {#if window.kind === 'git'}
            <GitView windowId={window.id} />
        {:else if window.kind === 'editor'}
            <EditorView windowId={window.id} {projectName} {codeFont} editorState={window.editorState} />
        {:else}
            <Terminal
                windowId={window.id}
                {isFocused}
                transparent={transparency > 0}
                {codeFont}
                onExit={window.command === 'setup' ? () => closeWindow(window.id) : undefined}
            />
        {/if}
    </div>
</section>
