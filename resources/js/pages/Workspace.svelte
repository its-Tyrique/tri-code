<script lang="ts">
    import Sidebar from '@/components/Sidebar.svelte';
    import Terminal from '@/components/Terminal.svelte';
    import type { Environment } from '@/types/workspace';

    interface Props {
        name: string;
        environments: Environment[];
    }

    let { name, environments }: Props = $props();
</script>

<svelte:head>
    <title>{name}</title>
</svelte:head>

<div class="flex h-full">
    <Sidebar {environments} />
    <div class="flex min-w-0 grow flex-col">
        <header class="flex h-9 shrink-0 items-center border-b border-edge bg-panel px-3 text-xs text-muted">
            {name}
        </header>
        <main class="min-h-0 grow p-2">
            <Terminal key="main" />
        </main>
    </div>
</div>
