<script lang="ts">
    import Canvas from '@/components/Canvas.svelte';
    import OpenProjectDialog from '@/components/OpenProjectDialog.svelte';
    import Shortcut from '@/components/Shortcut.svelte';
    import Sidebar from '@/components/Sidebar.svelte';
    import type { Direction } from '@/lib/neighbour';
    import { matchesShortcut, shortcutFor, shortcutLabel, type KeyAction } from '@/lib/shortcuts';
    import { closeWindow, focusWindow, openWindow } from '@/lib/windows';
    import { Plus } from '@lucide/svelte';
    import type { Environment, Window } from '@/types/workspace';

    interface Props {
        name: string;
        environments: Environment[];
        openProjectId: number | null;
        /** The open Project's Windows on its active workspace, in tiling order. */
        windows: Window[];
        focusedWindowId: number | null;
    }

    let { name, environments, openProjectId, windows, focusedWindowId }: Props = $props();

    let openProject = $derived(
        environments.flatMap((environment) => environment.projects).find((project) => project.id === openProjectId),
    );
    let isOpenProjectDialogOpen = $state(false);
    let canvas: ReturnType<typeof Canvas> | undefined = $state();

    const focusKeys: [KeyAction, Direction][] = [
        ['focusLeft', 'left'],
        ['focusDown', 'down'],
        ['focusUp', 'up'],
        ['focusRight', 'right'],
    ];

    // DESIGN.md: `primary` is the open Project's colour, everywhere in the app.
    $effect(() => {
        if (openProject) document.documentElement.style.setProperty('--primary', openProject.color);
        else document.documentElement.style.removeProperty('--primary');
    });

    // Capture phase, so the shortcut reaches us before a focused Terminal types it...
    function onWindowKeydown(event: KeyboardEvent) {
        // ...but not from a dialog, where the Canvas's Windows are out of reach.
        const isOnCanvas = !(event.target instanceof Element && event.target.closest('dialog'));
        const focusKey = focusKeys.find(([action]) => matchesShortcut(event, shortcutFor(action)));

        if (matchesShortcut(event, shortcutFor('openProject'))) {
            isOpenProjectDialogOpen = true;
        } else if (isOnCanvas && openProject && matchesShortcut(event, shortcutFor('newWindow'))) {
            openWindow(openProject.id);
        } else if (isOnCanvas && focusedWindowId !== null && matchesShortcut(event, shortcutFor('closeWindow'))) {
            closeWindow(focusedWindowId);
        } else if (isOnCanvas && canvas && focusKey) {
            const windowId = canvas.neighbourOf(focusKey[1]);
            if (windowId !== null) focusWindow(windowId);
        } else {
            return;
        }
        event.preventDefault();
        event.stopPropagation();
    }
</script>

<svelte:window onkeydowncapture={onWindowKeydown} />

<svelte:head>
    <title>{openProject ? `${openProject.name} · ${name}` : name}</title>
</svelte:head>

<div class="flex h-full">
    <Sidebar {environments} {openProjectId} onOpenProject={() => (isOpenProjectDialogOpen = true)} />
    <div class="flex min-w-0 grow flex-col">
        <header
            class="flex h-8.5 shrink-0 items-center gap-2.5 border-b border-border bg-card pr-1.5 pl-3 text-xs text-muted-foreground"
        >
            {#if openProject}
                <span class="font-medium text-foreground">{openProject.name}</span>
                <span class="min-w-0 truncate font-mono text-[11px]">{openProject.path}</span>
                <button
                    type="button"
                    class="ml-auto grid size-5.5 shrink-0 place-items-center rounded text-muted-foreground transition-colors duration-100 hover:bg-accent hover:text-foreground"
                    title="New window ({shortcutLabel(shortcutFor('newWindow'))})"
                    aria-label="New window"
                    onclick={() => openProject && openWindow(openProject.id)}
                >
                    <Plus size={14} />
                </button>
            {:else}
                {name}
            {/if}
        </header>
        {#if openProject}
            <!-- A new Canvas per Project: switching detaches its Terminals and attaches the other's. -->
            {#key openProject.id}
                <Canvas bind:this={canvas} {windows} {focusedWindowId} />
            {/key}
        {:else}
            <main class="grid min-h-0 grow place-items-center bg-canvas text-muted-foreground">
                <p class="flex items-center gap-1.5">
                    Pick a project in the sidebar, or open one with <Shortcut keys={shortcutFor('openProject')} />
                </p>
            </main>
        {/if}
    </div>
</div>

{#if isOpenProjectDialogOpen}
    <OpenProjectDialog {environments} onClose={() => (isOpenProjectDialogOpen = false)} />
{/if}
