<script lang="ts">
    import { editorExtensions, languageOf } from '@/lib/codemirror';
    import {
        closeTab,
        type EditorState as KeptState,
        keepTab,
        noTabs,
        openTab,
        saveEditorState,
        type Tabs,
    } from '@/lib/editorTabs';
    import {
        type Entry,
        fetchFile,
        fetchFolder,
        type FileContent,
        formatSize,
        gitColour,
        indentOf,
        isChangedOnDisk,
        joinPath,
        saveFile,
        splitFilePath,
    } from '@/lib/files';
    import { fileIcon } from '@/lib/fileIcons';
    import { fontStack, TERMINAL_FONT } from '@/lib/theme';
    import { guardWindow, reportUnsavedFiles } from '@/lib/unsavedFiles';
    import Button from '@/components/ui/Button.svelte';
    import Modal from '@/components/ui/Modal.svelte';
    import { EditorState, type Text } from '@codemirror/state';
    import { EditorView } from '@codemirror/view';
    import { ChevronDown, ChevronRight, ChevronsDownUp, PanelLeft, RefreshCw, X } from '@lucide/svelte';
    import { onMount, untrack } from 'svelte';
    import { SvelteMap, SvelteSet } from 'svelte/reactivity';

    interface Props {
        windowId: number;
        /** The Project's name, over the tree. */
        projectName: string;
        /** The Code font, or null for the default. */
        codeFont: string | null;
        /** What the Window had open when the page loaded; null for one that never opened a file. */
        editorState: KeptState | null;
    }

    let { windowId, projectName, codeFont, editorState }: Props = $props();

    /** One row of the tree: an entry, where it is, and how deep. */
    interface Row {
        path: string;
        depth: number;
        entry: Entry;
    }

    // The page owns these once it has loaded: it is the only one changing them, and it sends each
    // change back to the server, which hands them over again on the next load.
    const kept = untrack(() => editorState);
    let tabs = $state<Tabs>(
        kept ? { openPaths: kept.openPaths, activePath: kept.activePath, previewPath: kept.previewPath } : noTabs,
    );
    const expanded = new SvelteSet<string>(kept?.expandedFolders ?? []);
    let isTreeShown = $state(true);

    // Each listed folder's entries, by path; `''` is the Project's folder.
    const folders = new SvelteMap<string, Entry[]>();
    let treeError = $state<string | null>(null);

    // Each open file as read, and its editor state, so undo history and the cursor survive a tab switch.
    const contents = new SvelteMap<string, FileContent>();
    // Not reactive: CodeMirror owns these, and nothing on the page draws from them.
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    const editorStates = new Map<string, EditorState>();
    // Each open file's text as last read or saved, and its Stamp then: a save carries the Stamp.
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    const savedDocs = new Map<string, Text>();
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    const stamps = new Map<string, string>();
    // The open files whose text differs from what was last read or saved.
    const unsaved = new SvelteSet<string>();
    let fileError = $state<string | null>(null);
    let language = $state('Plain Text');
    let indent = $state('Spaces: 4');
    let cursor = $state({ line: 1, column: 1 });

    let editorElement = $state<HTMLDivElement>();
    let rootElement = $state<HTMLDivElement>();
    let view: EditorView | undefined;
    // The file the editor shows now, so a tab switch keeps its state under the right path.
    let inEditor: string | null = null;

    const rows = $derived(flatten('', 0));
    const shown = $derived(tabs.activePath === null ? null : (contents.get(tabs.activePath) ?? null));
    const shownPath = $derived(tabs.activePath === null ? null : splitFilePath(tabs.activePath));
    const hasText = $derived(shown !== null && shown.text !== null);
    const isShownUnsaved = $derived(tabs.activePath !== null && unsaved.has(tabs.activePath));

    function flatten(folder: string, depth: number): Row[] {
        return (folders.get(folder) ?? []).flatMap((entry) => {
            const path = joinPath(folder, entry.name);
            const row = { path, depth, entry };
            return entry.isFolder && expanded.has(path) ? [row, ...flatten(path, depth + 1)] : [row];
        });
    }

    async function list(folder: string) {
        try {
            const listing = await fetchFolder(windowId, folder);
            folders.set(folder, listing.entries);
            treeError = null;
        } catch (error) {
            treeError = (error as Error).message;
        }
    }

    async function toggle(path: string) {
        if (expanded.has(path)) {
            expanded.delete(path);
            return;
        }
        expanded.add(path);
        if (!folders.has(path)) await list(path);
    }

    /** Lists again every folder that is open, keeping what is open. */
    async function refresh() {
        await Promise.all(['', ...expanded].map(list));
    }

    function collapseAll() {
        expanded.clear();
    }

    /** Opens a file from the tree: a single click in the Preview Tab, a double-click kept. */
    function open(path: string, keep: boolean) {
        tabs = openTab(tabs, path, keep);
        // The Preview Tab's file it replaced is no longer open: let it go.
        for (const read of contents.keys()) {
            if (!tabs.openPaths.includes(read)) forget(read);
        }
        show(path);
    }

    /** Closes `path`'s tab, asking first when it has unsaved edits. */
    async function close(path: string) {
        if (unsaved.has(path)) {
            activate(path);
            const answer = await ask('unsaved', path);
            if (answer === 'cancel' || (answer === 'save' && !(await save(path)))) return;
        }
        forget(path);
        tabs = closeTab(tabs, path);
        if (tabs.activePath !== null) show(tabs.activePath);
    }

    /** Drops what was read for `path`, its undo history and any unsaved edits. */
    function forget(path: string) {
        if (inEditor === path) inEditor = null;
        contents.delete(path);
        editorStates.delete(path);
        savedDocs.delete(path);
        stamps.delete(path);
        if (unsaved.delete(path)) reportUnsavedFiles();
    }

    function activate(path: string) {
        tabs = { ...tabs, activePath: path };
        show(path);
    }

    /** Shows `path` in the editor, reading it first if it isn't yet. */
    async function show(path: string) {
        if (view && inEditor !== null && inEditor !== path && editorStates.has(inEditor)) {
            editorStates.set(inEditor, view.state);
        }
        inEditor = path;
        let content = contents.get(path);
        if (!content) {
            try {
                content = await fetchFile(windowId, path);
                contents.set(path, content);
                fileError = null;
            } catch (error) {
                fileError = (error as Error).message;
                return;
            }
        }
        if (inEditor !== path || content.text === null || !view) return;

        const name = splitFilePath(path).name;
        const description = languageOf(name);
        let state = editorStates.get(path);
        if (!state) {
            const support = await description?.load();
            if (inEditor !== path) return;
            state = EditorState.create({
                doc: content.text,
                extensions: [editorExtensions(content.isReadOnly), support ?? [], onUpdate],
            });
            editorStates.set(path, state);
            savedDocs.set(path, state.doc);
            stamps.set(path, content.stamp);
        }
        view.setState(state);
        language = description?.name ?? 'Plain Text';
        indent = indentOf(content.text);
        cursor = cursorOf(state);
    }

    function cursorOf(state: EditorState) {
        const head = state.selection.main.head;
        const line = state.doc.lineAt(head);
        return { line: line.number, column: head - line.from + 1 };
    }

    const onUpdate = EditorView.updateListener.of((update) => {
        if (update.selectionSet || update.docChanged) cursor = cursorOf(update.state);
        if (update.docChanged && inEditor !== null) noteText(inEditor, update.state.doc);
    });

    /** Marks `path` unsaved while `doc` differs from what was last read or saved. An edited Preview Tab is kept. */
    function noteText(path: string, doc: Text) {
        const saved = savedDocs.get(path);
        const isUnsaved = saved !== undefined && !doc.eq(saved);
        if (isUnsaved === unsaved.has(path)) return;
        if (isUnsaved) {
            unsaved.add(path);
            tabs = keepTab(tabs, path);
        } else {
            unsaved.delete(path);
        }
        reportUnsavedFiles();
    }

    /** The editor state of an open file: the editor's own for the one it shows. */
    function stateOf(path: string): EditorState | undefined {
        return inEditor === path && view ? view.state : editorStates.get(path);
    }

    /**
     * Saves `path` with the Stamp it was read with, so a file changed on disk since isn't overwritten
     * without asking; `stamp` null overwrites. Answers whether it was saved.
     */
    async function save(path: string, stamp: string | null = stamps.get(path) ?? null): Promise<boolean> {
        const doc = stateOf(path)?.doc;
        if (!doc || contents.get(path)?.isReadOnly) return false;
        try {
            stamps.set(path, await saveFile(windowId, path, doc.toString(), stamp));
            savedDocs.set(path, doc);
            fileError = null;
            // Typing may have gone on while it saved.
            noteText(path, stateOf(path)?.doc ?? doc);
            return true;
        } catch (error) {
            if (isChangedOnDisk(error)) {
                return (await ask('changed', path)) === 'overwrite' && save(path, null);
            }
            fileError = (error as Error).message;
            return false;
        }
    }

    /** Asks about each unsaved file before the Window closes or tri-code quits: false at a Cancel. */
    async function settle(): Promise<boolean> {
        for (const path of tabs.openPaths) {
            if (!unsaved.has(path)) continue;
            activate(path);
            const answer = await ask('unsaved', path);
            if (answer === 'cancel' || (answer === 'save' && !(await save(path)))) return false;
        }
        return true;
    }

    type Answer = 'save' | 'discard' | 'overwrite' | 'cancel';

    /** The question a dialog asks about a file: whether to save it, or overwrite it as it changed on disk. */
    let question = $state<{ kind: 'unsaved' | 'changed'; name: string; answer: (answer: Answer) => void } | null>(null);

    function ask(kind: 'unsaved' | 'changed', path: string): Promise<Answer> {
        question?.answer('cancel');
        return new Promise((resolve) => {
            question = {
                kind,
                name: splitFilePath(path).name,
                answer: (answer) => {
                    question = null;
                    resolve(answer);
                },
            };
        });
    }

    /** Mod+S saves the file shown, wherever the Window's focus is. */
    function onKeydown(event: KeyboardEvent) {
        if ((event.metaKey || event.ctrlKey) && !event.altKey && event.key.toLowerCase() === 's') {
            event.preventDefault();
            if (tabs.activePath !== null) save(tabs.activePath);
        }
    }

    // Keeps the tabs and the open folders on the server a moment after they change.
    let saveTimer: ReturnType<typeof setTimeout> | undefined;
    $effect(() => {
        const state: KeptState = { ...tabs, openPaths: [...tabs.openPaths], expandedFolders: [...expanded] };
        clearTimeout(saveTimer);
        saveTimer = setTimeout(() => saveEditorState(windowId, state).catch(() => {}), 400);
        return () => clearTimeout(saveTimer);
    });

    onMount(() => {
        view = new EditorView({ parent: editorElement });
        list('');
        for (const folder of expanded) list(folder);
        if (tabs.activePath !== null) show(tabs.activePath);
        // Heard from whatever inside the Window has focus: the editor, a tab, the tree.
        rootElement?.addEventListener('keydown', onKeydown);
        const stopGuarding = guardWindow(windowId, { hasUnsavedFiles: () => unsaved.size > 0, settle });
        return () => {
            stopGuarding();
            rootElement?.removeEventListener('keydown', onKeydown);
            view?.destroy();
        };
    });
</script>

<div
    class="flex h-full min-h-0"
    style:--code-font={fontStack(codeFont, TERMINAL_FONT)}
    role="group"
    aria-label="Editor"
    bind:this={rootElement}
>
    {#if isTreeShown}
        <aside class="flex w-55 shrink-0 flex-col border-r border-border bg-card">
            <div
                class="flex h-7 shrink-0 items-center gap-0.5 pr-1 pl-2.5 text-[11px] font-semibold tracking-[.06em] text-muted-foreground uppercase"
            >
                <span class="grow truncate">{projectName}</span>
                <button
                    type="button"
                    class="grid size-5.5 place-items-center rounded text-muted-foreground hover:bg-accent hover:text-foreground"
                    title="Refresh"
                    aria-label="Refresh"
                    onclick={refresh}
                >
                    <RefreshCw size={13} />
                </button>
                <button
                    type="button"
                    class="grid size-5.5 place-items-center rounded text-muted-foreground hover:bg-accent hover:text-foreground"
                    title="Collapse all"
                    aria-label="Collapse all"
                    onclick={collapseAll}
                >
                    <ChevronsDownUp size={13} />
                </button>
            </div>
            <div class="min-h-0 grow overflow-auto pb-2" role="tree" aria-label="Files">
                {#if treeError}
                    <p class="px-3 py-2 text-[12px] text-destructive">{treeError}</p>
                {/if}
                {#each rows as row (row.path)}
                    {@const colour = gitColour(row.entry.gitLetter)}
                    {@const isShown = shown?.path === row.path}
                    <button
                        type="button"
                        role="treeitem"
                        aria-selected={isShown}
                        aria-expanded={row.entry.isFolder ? expanded.has(row.path) : undefined}
                        class={[
                            'relative flex h-6 w-full items-center gap-1.5 pr-2 text-left text-[12.5px] hover:bg-accent',
                            isShown &&
                                'bg-[color-mix(in_srgb,var(--primary)_16%,transparent)] before:absolute before:inset-y-0 before:left-0 before:w-0.5 before:bg-primary hover:bg-[color-mix(in_srgb,var(--primary)_16%,transparent)]',
                            row.entry.isIgnored && 'text-muted-foreground',
                        ]}
                        style:padding-left="{6 + row.depth * 12}px"
                        title={row.path}
                        onclick={() => (row.entry.isFolder ? toggle(row.path) : open(row.path, false))}
                        ondblclick={() => !row.entry.isFolder && open(row.path, true)}
                    >
                        <span class="grid w-3 shrink-0 place-items-center text-muted-foreground">
                            {#if row.entry.isFolder}
                                {#if expanded.has(row.path)}<ChevronDown size={11} />{:else}<ChevronRight
                                        size={11}
                                    />{/if}
                            {/if}
                        </span>
                        <span class={['grid size-4 shrink-0 place-items-center', row.entry.isIgnored && 'opacity-50']}>
                            <!-- eslint-disable-next-line svelte/no-at-html-tags -- the SVG is built in fileIcons.ts from fixed shapes; a name only picks one -->
                            {@html fileIcon(row.entry.name, row.entry.isFolder, expanded.has(row.path))}
                        </span>
                        <span
                            class={['grow truncate', row.entry.isFolder && 'font-semibold']}
                            style:color={row.entry.isIgnored ? undefined : colour}
                        >
                            {row.entry.name}
                        </span>
                        {#if row.entry.gitLetter}
                            <span class="font-mono text-[10.5px] font-semibold" style:color={colour}>
                                {row.entry.gitLetter}
                            </span>
                        {:else if row.entry.hasChanges}
                            <span class="text-[10.5px] text-warning">•</span>
                        {/if}
                    </button>
                {/each}
            </div>
        </aside>
    {/if}

    <section class="flex min-w-0 grow flex-col bg-background">
        <div class="flex h-7.5 shrink-0 items-stretch border-b border-border bg-card">
            <button
                type="button"
                class="grid w-7.5 shrink-0 place-items-center text-muted-foreground hover:text-foreground"
                title={isTreeShown ? 'Hide files' : 'Show files'}
                aria-label={isTreeShown ? 'Hide files' : 'Show files'}
                aria-pressed={isTreeShown}
                onclick={() => (isTreeShown = !isTreeShown)}
            >
                <PanelLeft size={14} />
            </button>
            <div class="flex min-w-0 grow overflow-x-auto" role="tablist" aria-label="Open files">
                {#each tabs.openPaths as path (path)}
                    {@const name = splitFilePath(path).name}
                    {@const isActive = tabs.activePath === path}
                    {@const isUnsaved = unsaved.has(path)}
                    <div
                        class={[
                            'group relative flex shrink-0 items-center border-r border-border',
                            isActive
                                ? 'bg-background text-foreground before:absolute before:inset-x-0 before:top-0 before:h-0.5 before:bg-primary'
                                : 'text-muted-foreground hover:text-foreground',
                        ]}
                    >
                        <button
                            type="button"
                            role="tab"
                            aria-selected={isActive}
                            class="flex h-full items-center gap-1.5 pr-1 pl-2.5 text-[12px]"
                            title={path}
                            onclick={() => activate(path)}
                            ondblclick={() => (tabs = keepTab(tabs, path))}
                            onauxclick={(event) => event.button === 1 && close(path)}
                        >
                            <span class="grid size-4 shrink-0 place-items-center">
                                <!-- eslint-disable-next-line svelte/no-at-html-tags -- the SVG is built in fileIcons.ts from fixed shapes; a name only picks one -->
                                {@html fileIcon(name, false)}
                            </span>
                            <span class={[tabs.previewPath === path && 'italic']}>{name}</span>
                        </button>
                        <button
                            type="button"
                            class="group/close mr-1 grid size-4.5 place-items-center rounded text-muted-foreground opacity-0 group-hover:opacity-100 hover:bg-accent hover:text-foreground focus-visible:opacity-100"
                            class:opacity-100={isActive || isUnsaved}
                            title="Close {name}"
                            aria-label={isUnsaved ? `Close ${name}, unsaved` : `Close ${name}`}
                            onclick={() => close(path)}
                        >
                            {#if isUnsaved}
                                <span class="text-[10px] text-foreground group-hover/close:hidden">●</span>
                                <X size={12} class="hidden group-hover/close:block" />
                            {:else}
                                <X size={12} />
                            {/if}
                        </button>
                    </div>
                {/each}
            </div>
        </div>
        {#if shownPath}
            <div
                class="flex h-6.5 shrink-0 items-center gap-2 border-b border-border pr-1.5 pl-3 text-[11.5px] text-muted-foreground"
            >
                <span class="flex min-w-0 grow items-center gap-1 truncate">
                    {#each shownPath.folders as folder, index (index)}
                        <span>{folder}</span><span class="opacity-60">›</span>
                    {/each}
                    <span class="text-foreground">{shownPath.name}</span>
                </span>
                {#if hasText && !shown?.isReadOnly && tabs.activePath !== null}
                    {@const activePath = tabs.activePath}
                    <button
                        type="button"
                        class={[
                            'rounded px-1.5 py-0.5 hover:bg-accent',
                            isShownUnsaved ? 'font-semibold text-primary' : 'hover:text-foreground',
                        ]}
                        title="Save (Mod+S)"
                        onclick={() => save(activePath)}
                    >
                        Save
                    </button>
                {/if}
            </div>
        {/if}
        {#if fileError && hasText}
            <div
                class="shrink-0 border-b border-[color-mix(in_srgb,var(--destructive)_35%,transparent)] bg-[color-mix(in_srgb,var(--destructive)_10%,transparent)] px-3 py-1.5 text-[12px] text-destructive"
            >
                {fileError}
            </div>
        {/if}
        {#if shown?.isReadOnly && hasText}
            <div
                class="shrink-0 border-b border-[color-mix(in_srgb,var(--warning)_35%,transparent)] bg-[color-mix(in_srgb,var(--warning)_10%,transparent)] px-3 py-1.5 text-[12px]"
            >
                <span class="font-semibold text-warning">Read-only.</span>
                <span class="text-muted-foreground">
                    This file is {formatSize(shown.size)}; files over 5 MB open read-only.
                </span>
            </div>
        {/if}
        <div class={['min-h-0 grow', !hasText && 'hidden']} bind:this={editorElement}></div>
        {#if !hasText}
            <div class="m-auto p-8 text-center text-[12.5px] text-muted-foreground">
                {#if fileError}
                    <p class="text-destructive">{fileError}</p>
                {:else if shown?.isTooLarge}
                    <p>Too large to open</p>
                    <p class="mt-1 font-mono">{shownPath?.name} · {formatSize(shown.size)}</p>
                {:else if shown?.isBinary}
                    <p>Binary file</p>
                    <p class="mt-1 font-mono">{shownPath?.name} · {formatSize(shown.size)}</p>
                {:else}
                    <p>No file open</p>
                {/if}
            </div>
        {/if}
        {#if hasText}
            <div
                class="flex h-5.5 shrink-0 items-center gap-3.5 border-t border-border bg-card px-3 font-mono text-[11px] text-muted-foreground"
            >
                <span>Ln {cursor.line}, Col {cursor.column}</span>
                <span>{indent}</span>
                <span>UTF-8</span>
                {#if isShownUnsaved}<span class="text-warning">modified</span>{/if}
                <span class="ml-auto">{language}</span>
            </div>
        {/if}
    </section>
</div>

{#if question}
    {@const asked = question}
    {#if asked.kind === 'changed'}
        <Modal title="{asked.name} changed on disk" width={420} onClose={() => asked.answer('cancel')}>
            <p class="leading-normal text-muted-foreground">
                Something else wrote to it since you opened it, perhaps an agent. Overwrite it with your version?
            </p>
            {#snippet footer()}
                <Button variant="ghost" onclick={() => asked.answer('cancel')}>Cancel</Button>
                <Button variant="danger" onclick={() => asked.answer('overwrite')}>Overwrite</Button>
            {/snippet}
        </Modal>
    {:else}
        <Modal title="Save changes to {asked.name}?" width={420} onClose={() => asked.answer('cancel')}>
            <p class="leading-normal text-muted-foreground">Your changes are lost if you don't save them.</p>
            {#snippet footer()}
                <Button variant="ghost" onclick={() => asked.answer('discard')}>Don't save</Button>
                <Button variant="ghost" onclick={() => asked.answer('cancel')}>Cancel</Button>
                <Button variant="primary" onclick={() => asked.answer('save')}>Save</Button>
            {/snippet}
        </Modal>
    {/if}
{/if}
