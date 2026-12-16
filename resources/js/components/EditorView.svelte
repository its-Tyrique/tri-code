<script lang="ts">
    import { editorExtensions, languageOf } from '@/lib/codemirror';
    import {
        type Entry,
        fetchFile,
        fetchFolder,
        type FileContent,
        formatSize,
        gitColour,
        indentOf,
        joinPath,
        splitFilePath,
    } from '@/lib/files';
    import { fileIcon } from '@/lib/fileIcons';
    import { fontStack, TERMINAL_FONT } from '@/lib/theme';
    import { Compartment, EditorState } from '@codemirror/state';
    import { EditorView } from '@codemirror/view';
    import { ChevronDown, ChevronRight, ChevronsDownUp, RefreshCw } from '@lucide/svelte';
    import { onMount } from 'svelte';
    import { SvelteMap, SvelteSet } from 'svelte/reactivity';

    interface Props {
        windowId: number;
        /** The Project's name, over the tree. */
        projectName: string;
        /** The Code font, or null for the default. */
        codeFont: string | null;
    }

    let { windowId, projectName, codeFont }: Props = $props();

    /** One row of the tree: an entry, where it is, and how deep. */
    interface Row {
        path: string;
        depth: number;
        entry: Entry;
    }

    // Each listed folder's entries, by path; `''` is the Project's folder. Gone on reload until the
    // Window remembers its tree.
    const folders = new SvelteMap<string, Entry[]>();
    const expanded = new SvelteSet<string>();
    let treeError = $state<string | null>(null);

    let shown = $state<FileContent | null>(null);
    let fileError = $state<string | null>(null);
    let language = $state('Plain Text');
    let indent = $state('Spaces: 4');
    let cursor = $state({ line: 1, column: 1 });

    let editorElement = $state<HTMLDivElement>();
    let view: EditorView | undefined;
    const languageSlot = new Compartment();

    const rows = $derived(flatten('', 0));
    const shownPath = $derived(shown ? splitFilePath(shown.path) : null);
    const hasText = $derived(shown !== null && shown.text !== null);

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

    async function open(path: string) {
        try {
            const content = await fetchFile(windowId, path);
            shown = content;
            fileError = null;
            show(content);
        } catch (error) {
            fileError = (error as Error).message;
        }
    }

    // Read-only until the Editor Window can save: a change made here would have nowhere to go.
    function show(content: FileContent) {
        if (!view || content.text === null) return;
        const name = splitFilePath(content.path).name;
        view.setState(
            EditorState.create({
                doc: content.text,
                extensions: [editorExtensions(true), languageSlot.of([]), trackCursor],
            }),
        );
        cursor = { line: 1, column: 1 };
        indent = indentOf(content.text);
        const description = languageOf(name);
        language = description?.name ?? 'Plain Text';
        description?.load().then((support) => {
            if (shown?.path === content.path) view?.dispatch({ effects: languageSlot.reconfigure(support) });
        });
    }

    const trackCursor = EditorView.updateListener.of((update) => {
        if (!update.selectionSet && !update.docChanged) return;
        const head = update.state.selection.main.head;
        const line = update.state.doc.lineAt(head);
        cursor = { line: line.number, column: head - line.from + 1 };
    });

    onMount(() => {
        view = new EditorView({ parent: editorElement });
        list('');
        return () => view?.destroy();
    });
</script>

<div class="flex h-full min-h-0" style:--code-font={fontStack(codeFont, TERMINAL_FONT)}>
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
                    onclick={() => (row.entry.isFolder ? toggle(row.path) : open(row.path))}
                >
                    <span class="grid w-3 shrink-0 place-items-center text-muted-foreground">
                        {#if row.entry.isFolder}
                            {#if expanded.has(row.path)}<ChevronDown size={11} />{:else}<ChevronRight size={11} />{/if}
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

    <section class="flex min-w-0 grow flex-col bg-background">
        {#if shownPath}
            <div
                class="flex h-6.5 shrink-0 items-center gap-1 truncate border-b border-border px-3 text-[11.5px] text-muted-foreground"
            >
                {#each shownPath.folders as folder, index (index)}
                    <span>{folder}</span><span class="opacity-60">›</span>
                {/each}
                <span class="text-foreground">{shownPath.name}</span>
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
                <span class="ml-auto">{language}</span>
            </div>
        {/if}
    </section>
</div>
