<script lang="ts">
    import OpenProjectDialog from '@/components/OpenProjectDialog.svelte';
    import Sidebar from '@/components/Sidebar.svelte';
    import Terminal from '@/components/Terminal.svelte';
    import type { Environment } from '@/types/workspace';

    interface Props {
        name: string;
        environments: Environment[];
    }

    let { name, environments }: Props = $props();

    let isOpenProjectDialogOpen = $state(false);
    const local = $derived(environments.find((environment) => environment.destination === null));

    // Capture phase, so Alt O reaches us before a focused Terminal types it...
    function onWindowKeydown(event: KeyboardEvent) {
        if (event.altKey && !event.ctrlKey && !event.metaKey && event.code === 'KeyO') {
            event.preventDefault();
            event.stopPropagation();
            isOpenProjectDialogOpen = true;
        }
    }
</script>

<svelte:window onkeydowncapture={onWindowKeydown} />

<svelte:head>
    <title>{name}</title>
</svelte:head>

<div class="flex h-full">
    <Sidebar {environments} onOpenProject={() => (isOpenProjectDialogOpen = true)} />
    <div class="flex min-w-0 grow flex-col">
        <header class="flex h-9 shrink-0 items-center border-b border-edge bg-panel px-3 text-xs text-muted">
            {name}
        </header>
        <main class="min-h-0 grow p-2">
            <Terminal key="main" />
        </main>
    </div>
</div>

{#if isOpenProjectDialogOpen && local}
    <OpenProjectDialog environment={local} onClose={() => (isOpenProjectDialogOpen = false)} />
{/if}
