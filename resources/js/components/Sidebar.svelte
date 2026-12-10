<script lang="ts">
    import { router } from '@inertiajs/svelte';
    import AddEnvironmentDialog from '@/components/AddEnvironmentDialog.svelte';
    import AppearancePopover from '@/components/AppearancePopover.svelte';
    import Shortcut from '@/components/Shortcut.svelte';
    import { shortcutFor } from '@/lib/shortcuts';
    import RemoveDialog from '@/components/RemoveDialog.svelte';
    import {
        ChevronDown,
        FolderOpen,
        Palette,
        PanelLeftClose,
        PanelLeftOpen,
        Pencil,
        Server,
        Settings,
        Trash2,
    } from '@lucide/svelte';
    import { inputClass } from '@/lib/ui';
    import type { Environment, Project } from '@/types/workspace';

    interface Props {
        environments: Environment[];
        openProjectId: number | null;
        onOpenProject: () => void;
        onOpenSettings: () => void;
        /** The sidebar's inline style: its colour and blur at the bars' Transparency. */
        style?: string;
        /** Whether the sidebar is a rail of project chips, and how to open or collapse it. */
        collapsed: boolean;
        onToggle: () => void;
    }

    let { environments, openProjectId, onOpenProject, onOpenSettings, style, collapsed, onToggle }: Props = $props();

    let allProjects = $derived(environments.flatMap((environment) => environment.projects));

    // DESIGN.md: the open Project's row is its colour at 16% over `secondary`.
    function openBackground(project: Project): string | undefined {
        return project.id === openProjectId ? `color-mix(in oklab, ${project.color} 16%, var(--secondary))` : undefined;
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
            x: Math.min(event.clientX, window.innerWidth - 200),
            y: Math.min(event.clientY, window.innerHeight - 80),
        };
    }

    function onWindowKeydown(event: KeyboardEvent) {
        if (event.key === 'Escape') menu = null;
    }

    // The Project's appearance popover, by id so it reads the Project as the page last sent it.
    let appearing = $state<{ projectId: number; x: number; y: number } | null>(null);
    let appearingProject = $derived(
        environments
            .flatMap((environment) => environment.projects)
            .find((project) => project.id === appearing?.projectId),
    );

    function startAppearing(project: Project, x: number, y: number) {
        menu = null;
        // Kept inside the window, as the menu is, so the popover's first controls show.
        appearing = {
            projectId: project.id,
            x: Math.min(x, window.innerWidth - 280),
            y: Math.min(y, window.innerHeight - 340),
        };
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

<aside
    class="flex shrink-0 flex-col border-r border-border bg-sidebar text-sidebar-foreground {collapsed
        ? 'w-12'
        : 'w-55'}"
    {style}
>
    <div
        class="flex h-8.5 shrink-0 items-center px-3 text-[11px] font-semibold tracking-[.06em] text-muted-foreground uppercase {collapsed
            ? 'justify-center px-0'
            : ''}"
    >
        {#if !collapsed}Projects{/if}
        <button
            class="ml-auto grid size-6 place-items-center rounded text-muted-foreground normal-case hover:bg-accent hover:text-foreground"
            aria-label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'}
            title={collapsed ? 'Expand sidebar' : 'Collapse sidebar'}
            aria-expanded={!collapsed}
            onclick={onToggle}
        >
            {#if collapsed}<PanelLeftOpen size={14} />{:else}<PanelLeftClose size={14} />{/if}
        </button>
    </div>

    {#if collapsed}
        <nav class="grow overflow-auto py-1 [scrollbar-width:none]" aria-label="Projects">
            <div class="grid justify-items-center gap-1.5">
                {#each allProjects as project (project.id)}
                    <button
                        class="grid size-7 place-items-center rounded-[7px] text-xs font-bold text-background"
                        style:background={project.color}
                        class:ring-1={project.id === openProjectId}
                        class:ring-foreground={project.id === openProjectId}
                        aria-label={project.name}
                        aria-current={project.id === openProjectId ? 'true' : undefined}
                        title={project.name}
                        onclick={() => open(project)}
                    >
                        {project.name.charAt(0).toUpperCase()}
                    </button>
                {/each}
            </div>
        </nav>
        <div class="grid justify-items-center border-t border-border p-1.5">
            <button
                class="grid size-7 place-items-center rounded-[5px] text-muted-foreground hover:bg-accent hover:text-foreground"
                aria-label="Settings"
                title="Settings"
                onclick={onOpenSettings}
            >
                <Settings size={14} />
            </button>
        </div>
    {:else}
        <nav class="grow overflow-auto px-1.5 pt-1 pb-2 [scrollbar-width:none]" aria-label="Projects">
            {#each environments as environment (environment.id)}
                <section class="mt-3 first:mt-0">
                    {#if isTarget(renaming, 'environment', environment.id)}
                        <div class="flex h-6 items-center px-1">
                            <input
                                class="{inputClass} h-5.5 w-full text-xs"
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
                            class="group flex h-5 w-full items-center gap-1.5 rounded px-1 text-[11px] font-semibold tracking-[.06em] text-muted-foreground uppercase hover:text-foreground"
                            aria-expanded={!environment.collapsed}
                            title={environment.destination ?? 'This machine'}
                            onclick={() => toggle(environment)}
                            oncontextmenu={(event) => showMenu(event, { kind: 'environment', environment })}
                        >
                            <ChevronDown
                                size={12}
                                class="shrink-0 transition-transform duration-150 {environment.collapsed
                                    ? '-rotate-90'
                                    : ''}"
                            />
                            <span class="truncate">{environment.name}</span>
                            <span
                                class="size-1.75 shrink-0 rounded-full {environment.problem === null
                                    ? 'bg-success'
                                    : 'bg-destructive'}"
                            ></span>
                            {#if environment.destination}
                                <span
                                    class="ml-auto truncate font-mono text-[10.5px] font-normal tracking-normal normal-case opacity-0 transition-opacity group-hover:opacity-100"
                                >
                                    {environment.destination}
                                </span>
                            {/if}
                        </button>
                    {/if}

                    {#if environment.problem !== null}
                        <p class="mt-0.5 mb-1 pl-5.5 text-[11.5px] leading-[1.45] text-warning">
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
                        <div class="mt-0.5 grid gap-px">
                            {#each environment.projects as project (project.id)}
                                {#if isTarget(renaming, 'project', project.id)}
                                    <div class="flex items-center gap-2 rounded-md bg-secondary p-1">
                                        <span
                                            class="grid size-7 shrink-0 place-items-center rounded-[7px] text-xs font-bold text-background"
                                            style:background={project.color}
                                        >
                                            {project.name.charAt(0).toUpperCase()}
                                        </span>
                                        <input
                                            class="{inputClass} min-w-0 grow"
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
                                        class="flex w-full items-center gap-2 rounded-md p-1 text-left transition-colors duration-100 hover:bg-accent aria-[current=true]:font-medium aria-[current=true]:text-foreground"
                                        title={project.path}
                                        aria-current={project.id === openProjectId}
                                        style:background={openBackground(project)}
                                        onclick={() => open(project)}
                                        oncontextmenu={(event) => showMenu(event, { kind: 'project', project })}
                                    >
                                        <span
                                            class="grid size-7 shrink-0 place-items-center rounded-[7px] text-xs font-bold text-background"
                                            style:background={project.color}
                                        >
                                            {project.name.charAt(0).toUpperCase()}
                                        </span>
                                        <span class="min-w-0 grow truncate">{project.name}</span>
                                    </button>
                                {/if}
                            {:else}
                                <p class="py-1 pl-5.5 text-xs text-muted-foreground">No projects yet</p>
                            {/each}
                        </div>
                    {/if}
                </section>
            {/each}
        </nav>
    {/if}

    {#if !collapsed}
        <div class="grid gap-px border-t border-border p-1.5">
            <button
                class="flex h-7 w-full items-center gap-2 rounded-[5px] px-2 text-[12.5px] text-muted-foreground hover:bg-accent hover:text-foreground"
                onclick={onOpenProject}
            >
                <FolderOpen size={14} />Open project
                <span class="ml-auto"><Shortcut keys={shortcutFor('openProject')} /></span>
            </button>
            <button
                class="flex h-7 w-full items-center gap-2 rounded-[5px] px-2 text-[12.5px] text-muted-foreground hover:bg-accent hover:text-foreground"
                onclick={() => (isAddingEnvironment = true)}
            >
                <Server size={14} />Add environment
            </button>
            <button
                class="flex h-7 w-full items-center gap-2 rounded-[5px] px-2 text-[12.5px] text-muted-foreground hover:bg-accent hover:text-foreground"
                onclick={onOpenSettings}
            >
                <Settings size={14} />Settings
                <span class="ml-auto"><Shortcut keys={shortcutFor('settings')} /></span>
            </button>
        </div>
    {/if}

    {#if isAddingEnvironment}
        <AddEnvironmentDialog onClose={() => (isAddingEnvironment = false)} />
    {/if}

    {#if menu}
        {@const target = menu.target}
        <div
            class="menu-fade fixed z-50 grid min-w-48 rounded-lg border border-border bg-popover p-1 text-popover-foreground shadow-[0_18px_50px_-12px_var(--shadow)]"
            style:left="{menu.x}px"
            style:top="{menu.y}px"
            role="menu"
            use:focusFirstItem
        >
            <button
                class="flex items-center gap-2 rounded-[5px] px-2 py-1.25 text-left text-[12.5px] text-muted-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground focus:outline-none"
                role="menuitem"
                onclick={() => startRenaming(target)}
            >
                <Pencil size={14} />Rename
            </button>
            {#if target.kind === 'project'}
                <button
                    class="flex items-center gap-2 rounded-[5px] px-2 py-1.25 text-left text-[12.5px] text-muted-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground focus:outline-none"
                    role="menuitem"
                    onclick={() => startAppearing(target.project, menu?.x ?? 0, menu?.y ?? 0)}
                >
                    <Palette size={14} />Appearance…
                </button>
            {/if}
            {#if target.kind === 'project' || target.environment.destination !== null}
                <div class="mx-0.5 my-1 h-px bg-border"></div>
                <button
                    class="flex items-center gap-2 rounded-[5px] px-2 py-1.25 text-left text-[12.5px] text-destructive hover:bg-accent focus:bg-accent focus:outline-none"
                    role="menuitem"
                    onclick={() => startRemoving(target)}
                >
                    <Trash2 size={14} />Remove…
                </button>
            {/if}
        </div>
    {/if}

    {#if appearing && appearingProject}
        <AppearancePopover
            project={appearingProject}
            x={appearing.x}
            y={appearing.y}
            onClose={() => (appearing = null)}
        />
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
