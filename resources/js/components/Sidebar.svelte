<script lang="ts">
    import { router } from '@inertiajs/svelte';
    import AddEnvironmentDialog from '@/components/AddEnvironmentDialog.svelte';
    import type { Environment, Project } from '@/types/workspace';

    interface Props {
        environments: Environment[];
        openProjectId: number | null;
        onOpenProject: () => void;
    }

    let { environments, openProjectId, onOpenProject }: Props = $props();

    // Avatar colours from the old app's palette, picked by name so a Project keeps its colour.
    const palette = ['#7aa2f7', '#e5a54b', '#c792ea', '#89ddff', '#4ec27a', '#f78c6c', '#ff9cac', '#a0a8b4'];

    function colourOf(name: string): string {
        let hash = 0;
        for (const char of name) hash = (hash * 31 + char.charCodeAt(0)) >>> 0;
        return palette[hash % palette.length];
    }

    function open(project: Project) {
        router.put('/open-project', { project: project.id }, { preserveScroll: true, preserveState: true });
    }

    function toggle(environment: Environment) {
        router.patch(
            `/environments/${environment.id}`,
            { collapsed: !environment.collapsed },
            { preserveScroll: true, preserveState: true },
        );
    }

    let isAddingEnvironment = $state(false);
    let retryingEnvironmentId = $state<number | null>(null);

    function retry(environment: Environment) {
        retryingEnvironmentId = environment.id;
        router.post(
            `/environments/${environment.id}/check`,
            {},
            { preserveScroll: true, preserveState: true, onFinish: () => (retryingEnvironmentId = null) },
        );
    }
</script>

<aside class="flex w-66 shrink-0 flex-col border-r border-edge bg-panel text-[13px]">
    <div class="flex h-9 items-center px-3.5 text-xs font-semibold tracking-wide text-muted">Projects</div>

    <nav class="grow overflow-auto px-1.5 pt-1 pb-2" aria-label="Projects">
        {#each environments as environment (environment.id)}
            <section class="mt-2.5 first:mt-1">
                <button
                    class="flex h-6.5 w-full items-center gap-2 rounded-md px-2 text-[11px] font-semibold tracking-widest text-muted uppercase hover:text-ink"
                    aria-expanded={!environment.collapsed}
                    onclick={() => toggle(environment)}
                >
                    <span class="w-2.5 transition-transform" class:-rotate-90={environment.collapsed}>▾</span>
                    <span
                        class="size-1.75 shrink-0 rounded-full"
                        class:bg-ok={environment.problem === null}
                        class:bg-bad={environment.problem !== null}
                    ></span>
                    {environment.name}
                    <span class="ml-auto font-mono text-[11px] tracking-normal text-faint normal-case">
                        {environment.destination ?? 'this machine'}
                    </span>
                </button>

                {#if environment.problem !== null}
                    <p class="mx-2 mt-0.5 mb-1 pl-4.5 text-xs text-warn">
                        {environment.problem} ·
                        <button
                            class="text-accent hover:underline disabled:opacity-60"
                            disabled={retryingEnvironmentId === environment.id}
                            onclick={() => retry(environment)}
                        >
                            {retryingEnvironmentId === environment.id ? 'Retrying…' : 'Retry'}
                        </button>
                    </p>
                {/if}

                {#if !environment.collapsed}
                    {#each environment.projects as project (project.id)}
                        <button
                            class="flex h-8.5 w-full items-center gap-2.5 rounded-[7px] px-2 text-left hover:bg-raised aria-[current=true]:bg-accent-bg aria-[current=true]:text-white"
                            title={project.path}
                            aria-current={project.id === openProjectId}
                            onclick={() => open(project)}
                        >
                            <span
                                class="grid size-5.5 shrink-0 place-items-center rounded-md text-[10.5px] font-bold text-canvas"
                                style:background={colourOf(project.name)}
                            >
                                {project.name.charAt(0).toUpperCase()}
                            </span>
                            <span class="min-w-0 grow truncate">{project.name}</span>
                        </button>
                    {:else}
                        <p class="py-1 pr-2 pl-8.5 text-xs text-faint">No projects yet</p>
                    {/each}
                {/if}
            </section>
        {/each}
    </nav>

    <div class="grid gap-0.5 border-t border-edge p-1.5">
        <button
            class="flex h-7.5 w-full items-center gap-2.5 rounded-md px-2.5 text-muted hover:bg-raised hover:text-ink"
            onclick={onOpenProject}
        >
            <span class="w-4 text-center">+</span>Open project
            <kbd class="ml-auto rounded border border-edge px-1.25 font-mono text-[11px] text-faint">Alt O</kbd>
        </button>
        <button
            class="flex h-7.5 w-full items-center gap-2.5 rounded-md px-2.5 text-muted hover:bg-raised hover:text-ink"
            onclick={() => (isAddingEnvironment = true)}
        >
            <span class="w-4 text-center">⇄</span>Add environment
        </button>
        <button
            class="flex h-7.5 w-full items-center gap-2.5 rounded-md px-2.5 text-muted hover:bg-raised hover:text-ink"
        >
            <span class="w-4 text-center">⚙</span>Settings
        </button>
    </div>

    <AddEnvironmentDialog bind:isOpen={isAddingEnvironment} />
</aside>
