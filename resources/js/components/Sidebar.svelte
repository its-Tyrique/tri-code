<script lang="ts">
    import { router } from '@inertiajs/svelte';
    import AddEnvironmentDialog from '@/components/AddEnvironmentDialog.svelte';
    import Shortcut from '@/components/Shortcut.svelte';
    import { openProjectShortcut } from '@/lib/shortcuts';
    import RemoveDialog from '@/components/RemoveDialog.svelte';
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

    type Target = { kind: 'project'; project: Project } | { kind: 'environment'; environment: Environment };

    function urlOf(target: Target): string {
        return target.kind === 'project' ? `/projects/${target.project.id}` : `/environments/${target.environment.id}`;
    }

    function isTarget(target: Target | null, kind: Target['kind'], id: number): boolean {
        if (target === null || target.kind !== kind) return false;
        return (target.kind === 'project' ? target.project.id : target.environment.id) === id;
    }

    let menu = $state<{ target: Target; x: number; y: number } | null>(null);

    function showMenu(event: MouseEvent, target: Target) {
        event.preventDefault();
        // Kept inside the window, so a right-click near an edge still shows the whole menu.
        menu = {
            target,
            x: Math.min(event.clientX, window.innerWidth - 168),
            y: Math.min(event.clientY, window.innerHeight - 80),
        };
    }

    function onWindowKeydown(event: KeyboardEvent) {
        if (event.key === 'Escape') menu = null;
    }

    function focusFirstItem(menuElement: HTMLElement) {
        menuElement.querySelector('button')?.focus();
    }

    let renaming = $state<Target | null>(null);
    let draftName = $state('');

    function startRenaming(target: Target) {
        menu = null;
        renaming = target;
        draftName = target.kind === 'project' ? target.project.name : target.environment.name;
    }

    function selectAll(input: HTMLInputElement) {
        input.focus();
        input.select();
    }

    // An empty or unchanged name restores the old one; Enter and leaving the field save.
    function saveName() {
        const target = renaming;
        if (target === null) return;
        renaming = null;
        const name = draftName.trim();
        const oldName = target.kind === 'project' ? target.project.name : target.environment.name;
        if (name === '' || name === oldName) return;
        router.patch(urlOf(target), { name }, { preserveScroll: true, preserveState: true });
    }

    function onNameKeydown(event: KeyboardEvent) {
        if (event.key === 'Enter') {
            event.preventDefault();
            saveName();
        } else if (event.key === 'Escape') {
            renaming = null;
        }
    }

    let removing = $state<Target | null>(null);

    function startRemoving(target: Target) {
        menu = null;
        removing = target;
    }
</script>

<svelte:window onclick={() => (menu = null)} onblur={() => (menu = null)} onkeydown={onWindowKeydown} />

<aside class="flex w-66 shrink-0 flex-col border-r border-border bg-card text-[13px]">
    <div class="flex h-9 items-center px-3.5 text-xs font-semibold tracking-wide text-muted-foreground">Projects</div>

    <nav class="grow overflow-auto px-1.5 pt-1 pb-2" aria-label="Projects">
        {#each environments as environment (environment.id)}
            <section class="mt-2.5 first:mt-1">
                {#if isTarget(renaming, 'environment', environment.id)}
                    <div class="flex h-6.5 w-full items-center gap-2 rounded-md px-2">
                        <span class="w-2.5"></span>
                        <input
                            class="h-5.5 min-w-0 grow rounded border border-primary bg-canvas px-1.5 text-xs text-foreground outline-none"
                            bind:value={draftName}
                            maxlength="255"
                            aria-label="Environment name"
                            onkeydown={onNameKeydown}
                            onblur={saveName}
                            use:selectAll
                        />
                    </div>
                {:else}
                    <button
                        class="flex h-6.5 w-full items-center gap-2 rounded-md px-2 text-[11px] font-semibold tracking-widest text-muted-foreground uppercase hover:text-foreground"
                        aria-expanded={!environment.collapsed}
                        onclick={() => toggle(environment)}
                        oncontextmenu={(event) => showMenu(event, { kind: 'environment', environment })}
                    >
                        <span class="w-2.5 transition-transform" class:-rotate-90={environment.collapsed}>▾</span>
                        <span
                            class="size-1.75 shrink-0 rounded-full"
                            class:bg-success={environment.problem === null}
                            class:bg-destructive={environment.problem !== null}
                        ></span>
                        {environment.name}
                        <span class="ml-auto font-mono text-[11px] tracking-normal text-muted-foreground normal-case">
                            {environment.destination ?? 'this machine'}
                        </span>
                    </button>
                {/if}

                {#if environment.problem !== null}
                    <p class="mx-2 mt-0.5 mb-1 pl-4.5 text-xs text-warning">
                        {environment.problem} ·
                        <button
                            class="text-primary hover:underline disabled:opacity-60"
                            disabled={retryingEnvironmentId === environment.id}
                            onclick={() => retry(environment)}
                        >
                            {retryingEnvironmentId === environment.id ? 'Retrying…' : 'Retry'}
                        </button>
                    </p>
                {/if}

                {#if !environment.collapsed}
                    {#each environment.projects as project (project.id)}
                        {#if isTarget(renaming, 'project', project.id)}
                            <div class="flex h-8.5 w-full items-center gap-2.5 rounded-[7px] bg-secondary px-2">
                                <span
                                    class="grid size-5.5 shrink-0 place-items-center rounded-md text-[10.5px] font-bold text-background"
                                    style:background={colourOf(project.name)}
                                >
                                    {project.name.charAt(0).toUpperCase()}
                                </span>
                                <input
                                    class="h-6 min-w-0 grow rounded border border-primary bg-canvas px-1.5 text-foreground outline-none"
                                    bind:value={draftName}
                                    maxlength="255"
                                    aria-label="Project name"
                                    onkeydown={onNameKeydown}
                                    onblur={saveName}
                                    use:selectAll
                                />
                            </div>
                        {:else}
                            <button
                                class="flex h-8.5 w-full items-center gap-2.5 rounded-[7px] px-2 text-left hover:bg-accent aria-[current=true]:bg-primary/16 aria-[current=true]:text-white"
                                title={project.path}
                                aria-current={project.id === openProjectId}
                                onclick={() => open(project)}
                                oncontextmenu={(event) => showMenu(event, { kind: 'project', project })}
                            >
                                <span
                                    class="grid size-5.5 shrink-0 place-items-center rounded-md text-[10.5px] font-bold text-background"
                                    style:background={colourOf(project.name)}
                                >
                                    {project.name.charAt(0).toUpperCase()}
                                </span>
                                <span class="min-w-0 grow truncate">{project.name}</span>
                            </button>
                        {/if}
                    {:else}
                        <p class="py-1 pr-2 pl-8.5 text-xs text-muted-foreground">No projects yet</p>
                    {/each}
                {/if}
            </section>
        {/each}
    </nav>

    <div class="grid gap-0.5 border-t border-border p-1.5">
        <button
            class="flex h-7.5 w-full items-center gap-2.5 rounded-md px-2.5 text-muted-foreground hover:bg-accent hover:text-foreground"
            onclick={onOpenProject}
        >
            <span class="w-4 text-center">+</span>Open project
            <span class="ml-auto"><Shortcut keys={openProjectShortcut} /></span>
        </button>
        <button
            class="flex h-7.5 w-full items-center gap-2.5 rounded-md px-2.5 text-muted-foreground hover:bg-accent hover:text-foreground"
            onclick={() => (isAddingEnvironment = true)}
        >
            <span class="w-4 text-center">⇄</span>Add environment
        </button>
        <button
            class="flex h-7.5 w-full items-center gap-2.5 rounded-md px-2.5 text-muted-foreground hover:bg-accent hover:text-foreground"
        >
            <span class="w-4 text-center">⚙</span>Settings
        </button>
    </div>

    <AddEnvironmentDialog bind:isOpen={isAddingEnvironment} />

    {#if menu}
        {@const target = menu.target}
        <div
            class="fixed z-10 grid w-40 gap-0.5 rounded-md border border-border bg-card p-1 shadow-xl"
            style:left="{menu.x}px"
            style:top="{menu.y}px"
            role="menu"
            use:focusFirstItem
        >
            <button
                class="h-7 rounded px-2.5 text-left hover:bg-accent focus:bg-secondary focus:outline-none"
                role="menuitem"
                onclick={() => startRenaming(target)}
            >
                Rename
            </button>
            {#if target.kind === 'project' || target.environment.destination !== null}
                <button
                    class="h-7 rounded px-2.5 text-left text-destructive hover:bg-accent focus:bg-secondary focus:outline-none"
                    role="menuitem"
                    onclick={() => startRemoving(target)}
                >
                    Remove…
                </button>
            {/if}
        </div>
    {/if}

    {#if removing}
        <RemoveDialog
            title={removing.kind === 'project' ? removing.project.name : removing.environment.name}
            url={urlOf(removing)}
            onClose={() => (removing = null)}
        >
            {#if removing.kind === 'project'}
                The Project leaves the sidebar and its Terminal is ended. The folder
                <span class="font-mono text-foreground">{removing.project.path}</span> stays on disk.
            {:else}
                The Environment leaves the sidebar with its {removing.environment.projects.length === 1
                    ? '1 Project'
                    : `${removing.environment.projects.length} Projects`}, and their Terminals are ended. Their folders
                on <span class="font-mono text-foreground">{removing.environment.destination}</span> stay where they are.
            {/if}
        </RemoveDialog>
    {/if}
</aside>
