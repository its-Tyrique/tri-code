<script lang="ts">
    import { answerQuit } from '@/lib/unsavedFiles';
    import { untrack } from 'svelte';
    import { holdBlur, holdKeydown, holdKeyup } from '@/lib/hold.svelte';
    import Canvas from '@/components/Canvas.svelte';
    import NewWindowMenu from '@/components/NewWindowMenu.svelte';
    import TabStrip from '@/components/TabStrip.svelte';
    import CommandPalette from '@/components/CommandPalette.svelte';
    import type { PaletteCommand } from '@/lib/palette';
    import NewWorktreeDialog from '@/components/NewWorktreeDialog.svelte';
    import OpenProjectDialog from '@/components/OpenProjectDialog.svelte';
    import SettingsDialog from '@/components/SettingsDialog.svelte';
    import Shortcut from '@/components/Shortcut.svelte';
    import Sidebar from '@/components/Sidebar.svelte';
    import StatusLine from '@/components/StatusLine.svelte';
    import WorkspaceButtons from '@/components/WorkspaceButtons.svelte';
    import AgentNotice from '@/components/AgentNotice.svelte';
    import { windowTitle } from '@/lib/windowKinds';
    import { isFor, watchPageEvents, type Notice } from '@/lib/pageEvents';
    import { Toaster, toast } from 'svelte-sonner';
    import { markClosing } from '@/lib/closing';
    import type { Direction } from '@/lib/neighbour';
    import {
        matchesShortcut,
        shortcutFor,
        workspaceAction,
        workspaceOf,
        workspaces,
        type KeyAction,
    } from '@/lib/shortcuts';
    import { setSidebarCollapsed } from '@/lib/settings';
    import { applyInterfaceFont, applyTheme } from '@/lib/theme';
    import { surfaceStyle } from '@/lib/transparency';
    import { minimizedLast } from '@/lib/canvasWindows';
    import { droppedText, typeAt } from '@/lib/fileDrop';
    import {
        closeWindow,
        focusWindow,
        goToWorkspace,
        maximizeWindow,
        minimizeWindow,
        openEditorWindow,
        openGitWindow,
        openWindow,
        sendWindow,
    } from '@/lib/windows';
    import { lookOf } from '@/lib/worktrees';
    import { router } from '@inertiajs/svelte';
    import type { Command, Environment, Project, Settings, Window } from '@/types/workspace';

    interface Props {
        name: string;
        environments: Environment[];
        openProjectId: number | null;
        /** The open Project's Windows on its active workspace, in tiling order. */
        windows: Window[];
        focusedWindowId: number | null;
        /** How many Windows each of the open Project's workspaces has, 0 to 3. */
        workspaceCounts: number[];
        /** What the New Window menu offers. */
        commands: Command[];
        settings: Settings;
        /** tri-code's version, for the status line. */
        version: string;
    }

    let {
        name,
        environments,
        openProjectId,
        windows,
        focusedWindowId,
        workspaceCounts,
        commands,
        settings,
        version,
    }: Props = $props();

    let allProjects = $derived(environments.flatMap((environment) => environment.projects));
    let openProject = $derived(allProjects.find((project) => project.id === openProjectId));
    // A Worktree wears its repo's colour and Backdrop.
    let look = $derived(openProject ? lookOf(openProject, allProjects) : undefined);
    // The bars (sidebar and header) take the Windows' Transparency only when the Project says so.
    let barTransparency = $derived(look?.transparentBars ? look.transparency : 0);
    let barFrosted = $derived(look?.frosted ?? false);
    let sidebarStyle = $derived(surfaceStyle('sidebar', barTransparency, barFrosted));
    let headerStyle = $derived(surfaceStyle('card', barTransparency, barFrosted));
    let isOpenProjectDialogOpen = $state(false);
    // The repo New worktree makes a Worktree of; null while the dialog is shut.
    let worktreeRepo = $state<Project | null>(null);
    let isSettingsOpen = $state(false);
    let isPaletteOpen = $state(false);

    /** Everything the Command Palette can run now: what the toolbar, title bars and keys do. */
    function paletteCommands(): PaletteCommand[] {
        const list: PaletteCommand[] = [];
        const add = (group: string, id: string, title: string, run: () => void, shortcut?: string, hint?: string) =>
            list.push({ id, title, group, run, shortcut, hint });
        const project = openProject;
        if (project) {
            for (const command of commands) {
                add('New', `new-${command.id}`, `New ${command.name}`, () => openWindow(project.id, command.id));
            }
            add('New', 'new-git', 'New Git window', () => openGitWindow(project.id));
            add('New', 'new-editor', 'New Editor window', () => openEditorWindow(project.id), shortcutFor('newEditor'));
        }
        if (focused) {
            const id = focused.id;
            add('Window', 'close', 'Close window', () => closeWindow(id), shortcutFor('closeWindow'));
            add('Window', 'minimize', 'Minimise window', () => minimizeWindow(id), shortcutFor('minimizeWindow'));
            add(
                'Window',
                'maximize',
                focused.isMaximized ? 'Restore window' : 'Maximise window',
                () => maximizeWindow(id, !focused?.isMaximized),
                shortcutFor('maximizeWindow'),
            );
            for (const workspace of workspaces) {
                if (project && workspace !== project.workspace) {
                    const action = workspaceAction('sendToWorkspace', workspace);
                    add(
                        'Window',
                        `send-${workspace}`,
                        `Send window to workspace ${workspace + 1}`,
                        () => sendWindow(id, workspace),
                        shortcutFor(action),
                    );
                }
            }
        }
        const last = minimizedLast(windows);
        if (last)
            add(
                'Window',
                'restore',
                'Bring back the last minimised window',
                () => focusWindow(last.id),
                shortcutFor('restoreWindow'),
            );
        for (const window of windows) {
            const hint = window.minimizedAt ? 'minimised' : undefined;
            add(
                'Go to window',
                `window-${window.id}`,
                windowTitle(window, commands).name,
                () => focusWindow(window.id),
                undefined,
                hint,
            );
        }
        if (project) {
            for (const workspace of workspaces) {
                if (workspace === project.workspace) continue;
                const action = workspaceAction('goToWorkspace', workspace);
                add(
                    'Workspace',
                    `workspace-${workspace}`,
                    `Go to workspace ${workspace + 1}`,
                    () => goToWorkspace(project.id, workspace),
                    shortcutFor(action),
                );
            }
        }
        for (const other of allProjects) {
            if (other.id === openProjectId) continue;
            const open = () =>
                router.put('/open-project', { project: other.id }, { preserveScroll: true, preserveState: true });
            add('Switch project', `project-${other.id}`, other.title ?? other.name, open, undefined, other.path);
        }
        add('App', 'open-project', 'Open project…', () => (isOpenProjectDialogOpen = true), shortcutFor('openProject'));
        if (look) {
            const repo = look;
            add('App', 'new-worktree', 'New worktree…', () => (worktreeRepo = repo), shortcutFor('newWorktree'));
        }
        add('App', 'settings', 'Settings', () => (isSettingsOpen = true), shortcutFor('settings'));
        add(
            'App',
            'sidebar',
            settings.sidebarCollapsed ? 'Expand sidebar' : 'Collapse sidebar',
            toggleSidebar,
            shortcutFor('sidebar'),
        );
        return list;
    }
    let canvas: ReturnType<typeof Canvas> | undefined = $state();
    let focused = $derived(windows.find((window) => window.id === focusedWindowId));

    const focusKeys: [KeyAction, Direction][] = [
        ['focusLeft', 'left'],
        ['focusDown', 'down'],
        ['focusUp', 'up'],
        ['focusRight', 'right'],
    ];

    // The Theme is the page's: the light colours hang off the root element.
    $effect(() => applyTheme(settings.theme));
    $effect(() => applyInterfaceFont(settings.interfaceFont));

    // DESIGN.md: `primary` is the open Project's colour, everywhere in the app.
    $effect(() => {
        if (look) document.documentElement.style.setProperty('--primary', look.color);
        else document.documentElement.style.removeProperty('--primary');
    });

    // DESIGN.md › Parts › Toasts: the message, then which Window said it (and its Project, when that isn't
    // the open one); Show focuses that Window when it is on the Canvas.
    function showNotice(notice: Notice) {
        const project =
            notice.projectId === openProjectId
                ? undefined
                : environments
                      .flatMap((environment) => environment.projects)
                      .find((project) => project.id === notice.projectId);
        const window = windows.find((window) => window.id === notice.windowId);
        const duration = 8000;
        toast.custom(AgentNotice, {
            duration,
            componentProps: {
                from: notice.from,
                icon: window ? windowTitle(window, commands).icon : 'SquareTerminal',
                message: notice.message,
                project: project?.name,
                onShow: window ? () => focusWindow(notice.windowId) : undefined,
                duration,
            },
        });
    }

    // An agent changes the Canvas from the server, or asks for the user: the page hears it (ADR 0004).
    $effect(() =>
        watchPageEvents((event) => {
            if (event.type === 'notice') showNotice(event);
            else if (event.type === 'quitRequested') answerQuit();
            else if (event.type === 'windowShown') router.reload();
            else if (event.type === 'filesDropped') {
                const windowId = typeAt(event.x, event.y, droppedText(event.paths));
                // Read without tracking, so a change of focus never reopens the event socket...
                if (windowId !== null && windowId !== untrack(() => focusedWindowId)) focusWindow(windowId);
            } else if (event.closing !== undefined) markClosing(event.closing);
            else if (isFor(event, openProjectId))
                router.reload({ only: ['windows', 'focusedWindowId', 'workspaceCounts'] });
        }),
    );

    function toggleSidebar() {
        setSidebarCollapsed(!settings.sidebarCollapsed);
    }

    // Capture phase, so the shortcut reaches us before a focused Terminal types it...
    function onWindowKeydown(event: KeyboardEvent) {
        holdKeydown(event);
        // ...but not from a dialog, where the Canvas's Windows are out of reach.
        const isOnCanvas = !(event.target instanceof Element && event.target.closest('dialog'));
        // In a text field ⌘ arrows move the caret and ⌘↵ is the field's own; a Terminal's textarea is not one.
        const isTyping =
            event.target instanceof HTMLInputElement ||
            (event.target instanceof HTMLTextAreaElement &&
                !event.target.classList.contains('xterm-helper-textarea')) ||
            (event.target instanceof HTMLElement && event.target.isContentEditable);
        const focusKey = isTyping
            ? undefined
            : focusKeys.find(([action]) => matchesShortcut(event, shortcutFor(action)));
        const goToWorkspaceKey = workspaceOf(event, 'goToWorkspace');
        const sendToWorkspaceKey = workspaceOf(event, 'sendToWorkspace');

        if (matchesShortcut(event, shortcutFor('openProject'))) {
            isOpenProjectDialogOpen = true;
        } else if (matchesShortcut(event, shortcutFor('newWorktree'))) {
            if (look) worktreeRepo = look;
        } else if (matchesShortcut(event, shortcutFor('sidebar'))) {
            toggleSidebar();
        } else if (matchesShortcut(event, shortcutFor('settings'))) {
            isSettingsOpen = true;
        } else if (matchesShortcut(event, shortcutFor('palette'))) {
            isPaletteOpen = !isPaletteOpen;
        } else if (
            isOnCanvas &&
            openProject &&
            (matchesShortcut(event, shortcutFor('newWindow')) ||
                (!isTyping && matchesShortcut(event, shortcutFor('newShell'))))
        ) {
            openWindow(openProject.id);
        } else if (isOnCanvas && openProject && matchesShortcut(event, shortcutFor('newEditor'))) {
            openEditorWindow(openProject.id);
        } else if (isOnCanvas && focusedWindowId !== null && matchesShortcut(event, shortcutFor('closeWindow'))) {
            closeWindow(focusedWindowId);
        } else if (isOnCanvas && focusedWindowId !== null && matchesShortcut(event, shortcutFor('minimizeWindow'))) {
            minimizeWindow(focusedWindowId);
        } else if (isOnCanvas && focused && matchesShortcut(event, shortcutFor('maximizeWindow'))) {
            maximizeWindow(focused.id, !focused.isMaximized);
        } else if (isOnCanvas && matchesShortcut(event, shortcutFor('restoreWindow'))) {
            const last = minimizedLast(windows);
            if (last) focusWindow(last.id);
        } else if (isOnCanvas && canvas && focusKey) {
            const windowId = canvas.neighbourOf(focusKey[1]);
            if (windowId !== null) focusWindow(windowId);
        } else if (isOnCanvas && openProject && goToWorkspaceKey !== undefined) {
            if (goToWorkspaceKey !== openProject.workspace) goToWorkspace(openProject.id, goToWorkspaceKey);
        } else if (isOnCanvas && openProject && focusedWindowId !== null && sendToWorkspaceKey !== undefined) {
            if (sendToWorkspaceKey !== openProject.workspace) sendWindow(focusedWindowId, sendToWorkspaceKey);
        } else {
            return;
        }
        event.preventDefault();
        event.stopPropagation();
    }
</script>

<svelte:window onkeydowncapture={onWindowKeydown} onkeyupcapture={holdKeyup} onblur={holdBlur} />

<svelte:head>
    <title>{openProject ? `${openProject.name} · ${name}` : name}</title>
</svelte:head>

<div class="flex h-full">
    <Sidebar
        {environments}
        {openProjectId}
        onOpenProject={() => (isOpenProjectDialogOpen = true)}
        onNewWorktree={(repo: Project) => (worktreeRepo = repo)}
        onOpenSettings={() => (isSettingsOpen = true)}
        style={sidebarStyle}
        collapsed={settings.sidebarCollapsed}
        onToggle={toggleSidebar}
    />
    <div class="flex min-w-0 grow flex-col">
        <header
            class="flex h-8.5 shrink-0 items-center gap-2.5 border-b border-border bg-card pr-1.5 pl-3 text-xs text-muted-foreground"
            style={headerStyle}
        >
            {#if openProject}
                <WorkspaceButtons project={openProject} {workspaceCounts} />
                <TabStrip {windows} {focusedWindowId} {commands} />
                <NewWindowMenu projectId={openProject.id} {commands} />
                <span class="ml-auto shrink-0 font-medium text-foreground">{openProject.name}</span>
                <span class="max-w-[40%] min-w-0 truncate font-mono text-[11px]">{openProject.path}</span>
            {:else}
                {name}
            {/if}
        </header>
        {#if openProject}
            <!-- A new Canvas per Project: switching detaches its Terminals and attaches the other's. -->
            {#key openProject.id}
                <Canvas
                    bind:this={canvas}
                    {windows}
                    {focusedWindowId}
                    workspace={openProject.workspace}
                    background={look?.background ?? openProject.background}
                    accent={look?.color ?? openProject.color}
                    dim={look?.dim ?? openProject.dim}
                    gap={settings.gap}
                    transparency={look?.transparency ?? openProject.transparency}
                    frosted={look?.frosted ?? openProject.frosted}
                    codeFont={settings.codeFont}
                />
            {/key}
        {:else}
            <main class="grid min-h-0 grow place-items-center bg-canvas text-muted-foreground">
                <p class="flex items-center gap-1.5">
                    Pick a project in the sidebar, or open one with <Shortcut keys={shortcutFor('openProject')} />
                </p>
            </main>
        {/if}
        <StatusLine projectId={openProjectId} {version} />
    </div>
</div>

{#if worktreeRepo}
    <NewWorktreeDialog repo={worktreeRepo} onClose={() => (worktreeRepo = null)} />
{/if}
{#if isOpenProjectDialogOpen}
    <OpenProjectDialog {environments} onClose={() => (isOpenProjectDialogOpen = false)} />
{/if}

{#if isPaletteOpen}
    <CommandPalette commands={paletteCommands()} onClose={() => (isPaletteOpen = false)} />
{/if}

{#if isSettingsOpen}
    <SettingsDialog {settings} onClose={() => (isSettingsOpen = false)} />
{/if}

<Toaster position="bottom-right" offset={{ bottom: 40, right: 14 }} gap={8} />
