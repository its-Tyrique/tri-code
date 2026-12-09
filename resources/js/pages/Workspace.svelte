<script lang="ts">
    import OpenProjectDialog from '@/components/OpenProjectDialog.svelte';
    import Shortcut from '@/components/Shortcut.svelte';
    import { matchesShortcut, openProjectShortcut } from '@/lib/shortcuts';
    import Sidebar from '@/components/Sidebar.svelte';
    import Terminal from '@/components/Terminal.svelte';
    import { SquareTerminal } from '@lucide/svelte';
    import type { Environment } from '@/types/workspace';

    interface Props {
        name: string;
        environments: Environment[];
        openProjectId: number | null;
    }

    let { name, environments, openProjectId }: Props = $props();

    let openProject = $derived(
        environments.flatMap((environment) => environment.projects).find((project) => project.id === openProjectId),
    );
    let isOpenProjectDialogOpen = $state(false);

    // DESIGN.md: `primary` is the open Project's colour, everywhere in the app.
    $effect(() => {
        if (openProject) document.documentElement.style.setProperty('--primary', openProject.color);
        else document.documentElement.style.removeProperty('--primary');
    });

    // Capture phase, so the shortcut reaches us before a focused Terminal types it...
    function onWindowKeydown(event: KeyboardEvent) {
        if (matchesShortcut(event, openProjectShortcut)) {
            event.preventDefault();
            event.stopPropagation();
            isOpenProjectDialogOpen = true;
        }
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
            class="flex h-8.5 shrink-0 items-center gap-2.5 border-b border-border bg-card px-3 text-xs text-muted-foreground"
        >
            {#if openProject}
                <span class="font-medium text-foreground">{openProject.name}</span>
                <span class="truncate font-mono text-[11px]">{openProject.path}</span>
            {:else}
                {name}
            {/if}
        </header>
        <main class="min-h-0 grow bg-canvas p-3">
            {#if openProject}
                <!-- One Window for now; the Canvas tiles more of them next. -->
                <section
                    class="flex h-full flex-col overflow-hidden rounded-md border border-primary bg-background shadow-[0_0_0_1px_var(--primary)]"
                >
                    <header
                        class="flex h-7 shrink-0 items-center gap-1.75 border-b border-border bg-card pr-1 pl-2.5 text-xs"
                    >
                        <SquareTerminal size={14} class="text-muted-foreground" />
                        <span class="truncate">shell</span>
                    </header>
                    <div class="min-h-0 grow">
                        <!-- A new Terminal per Project: switching detaches one and attaches the other. -->
                        {#key openProject.id}
                            <Terminal project={openProject.id} />
                        {/key}
                    </div>
                </section>
            {:else}
                <div class="grid h-full place-items-center text-muted-foreground">
                    <p class="flex items-center gap-1.5">
                        Pick a project in the sidebar, or open one with <Shortcut keys={openProjectShortcut} />
                    </p>
                </div>
            {/if}
        </main>
    </div>
</div>

{#if isOpenProjectDialogOpen}
    <OpenProjectDialog {environments} onClose={() => (isOpenProjectDialogOpen = false)} />
{/if}
