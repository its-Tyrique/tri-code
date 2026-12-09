<script lang="ts">
    import Sidebar from '@/components/Sidebar.svelte';
    import Terminal from '@/components/Terminal.svelte';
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
</script>

<svelte:head>
    <title>{openProject ? `${openProject.name} · ${name}` : name}</title>
</svelte:head>

<div class="flex h-full">
    <Sidebar {environments} {openProjectId} />
    <div class="flex min-w-0 grow flex-col">
        <header class="flex h-9 shrink-0 items-center gap-2.5 border-b border-edge bg-panel px-3 text-xs text-muted">
            {#if openProject}
                <span class="text-ink">{openProject.name}</span>
                <span class="truncate font-mono text-faint">{openProject.path}</span>
            {:else}
                {name}
            {/if}
        </header>
        <main class="min-h-0 grow p-2">
            {#if openProject}
                <!-- A new Terminal per Project: switching detaches one and attaches the other. -->
                {#key openProject.id}
                    <Terminal project={openProject.id} />
                {/key}
            {:else}
                <div class="grid h-full place-items-center text-sm text-faint">
                    Pick a project in the sidebar, or open one with Alt O.
                </div>
            {/if}
        </main>
    </div>
</div>
