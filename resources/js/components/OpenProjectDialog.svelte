<script lang="ts">
    import { onMount, tick } from 'svelte';
    import { router } from '@inertiajs/svelte';
    import { Braces, CornerLeftUp, Folder as FolderIcon } from '@lucide/svelte';
    import Shortcut from '@/components/Shortcut.svelte';
    import Button from '@/components/ui/Button.svelte';
    import Modal from '@/components/ui/Modal.svelte';
    import { matchesShortcut } from '@/lib/shortcuts';
    import { inputClass } from '@/lib/ui';
    import type { Environment } from '@/types/workspace';

    interface Props {
        environments: Environment[];
        onClose: () => void;
    }

    interface Folder {
        name: string;
        path: string;
        /** Whether the folder is a git repository (it holds a `.git`). */
        repository: boolean;
    }

    /** The folder being browsed, as the folder listing endpoint returns it. */
    interface FolderListing {
        path: string;
        parent: string | null;
        folders: Folder[];
        /** The `.code-workspace` files here: each opens this folder. */
        workspaces: Folder[];
    }

    let { environments, onClose }: Props = $props();

    /** The Environment chosen in the dialog; Local until another is picked. */
    let chosenEnvironmentId = $state<number | null>(null);
    const environment = $derived(
        environments.find((candidate) => candidate.id === chosenEnvironmentId) ??
            environments.find((candidate) => candidate.destination === null) ??
            environments[0],
    );

    let pathInput: HTMLInputElement;
    let rows: HTMLDivElement;

    let listing = $state<FolderListing | null>(null);
    let typedPath = $state('');
    let isShowingHidden = $state(false);
    let isLoading = $state(false);
    let isOpening = $state(false);
    let error = $state<string | null>(null);
    /** Counts listings asked for, so a slow answer from an Environment left behind is ignored. */
    let latestBrowse = 0;

    onMount(() => {
        pathInput.focus();
        void browse(null);
    });

    async function browse(path: string | null) {
        const trimmedPath = path?.trim() ?? '';
        const query =
            `hidden=${isShowingHidden}` + (trimmedPath === '' ? '' : `&path=${encodeURIComponent(trimmedPath)}`);

        const browseNumber = ++latestBrowse;
        isLoading = true;
        try {
            const response = await fetch(`/environments/${environment.id}/folders?${query}`, {
                headers: { Accept: 'application/json' },
            });
            const body = await response.json();
            if (browseNumber !== latestBrowse) return;
            if (!response.ok) {
                error = body.errors?.path?.[0] ?? body.message ?? 'The folders could not be listed.';
                return;
            }
            listing = body as FolderListing;
            typedPath = listing.path;
            error = null;
        } catch {
            if (browseNumber === latestBrowse) error = 'The folders could not be listed.';
        } finally {
            if (browseNumber === latestBrowse) isLoading = false;
        }
    }

    function chooseEnvironment(event: Event) {
        chosenEnvironmentId = Number((event.currentTarget as HTMLSelectElement).value);
        listing = null;
        typedPath = '';
        error = null;
        void browse(null);
    }

    async function goInto(path: string) {
        await browse(path);
        await tick();
        rows.querySelector('button')?.focus();
    }

    function open() {
        if (listing === null || isOpening) return;

        router.post(
            '/projects',
            { environment: environment.id, path: listing.path },
            {
                preserveScroll: true,
                preserveState: true,
                onStart: () => (isOpening = true),
                onFinish: () => (isOpening = false),
                onSuccess: () => onClose(),
                onError: (errors) => (error = errors.path ?? errors.environment ?? 'The folder could not be opened.'),
            },
        );
    }

    /** The last part of a folder's path, as the row names it. */
    function folderName(path: string | undefined): string {
        return path?.split(/[\\/]/).filter(Boolean).pop() ?? '';
    }

    /** Whether a folder is already a Project on this Environment, so it is in the sidebar. */
    function isOpenProject(path: string): boolean {
        return environment.projects.some((project) => project.path === path);
    }

    function toggleHidden() {
        isShowingHidden = !isShowingHidden;
        if (listing !== null) void browse(listing.path);
    }

    const openShortcut = 'Mod+Enter';

    function onDialogKeydown(event: KeyboardEvent) {
        if (matchesShortcut(event, openShortcut)) {
            event.preventDefault();
            open();
        }
    }

    function onPathKeydown(event: KeyboardEvent) {
        if (event.key === 'Enter' && !event.metaKey && !event.ctrlKey) {
            event.preventDefault();
            void browse(typedPath);
        } else if (event.key === 'ArrowDown') {
            event.preventDefault();
            rows.querySelector('button')?.focus();
        }
    }

    function onRowKeydown(event: KeyboardEvent) {
        if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
        event.preventDefault();

        const buttons = [...rows.querySelectorAll('button')];
        const index = buttons.indexOf(event.currentTarget as HTMLButtonElement);
        const next = event.key === 'ArrowDown' ? buttons[index + 1] : buttons[index - 1];
        (next ?? (event.key === 'ArrowUp' ? pathInput : null))?.focus();
    }
</script>

<Modal title="Open project" width={640} {onClose}>
    {#snippet header()}
        <select
            class="{inputClass} h-6 pr-1 text-xs"
            aria-label="Environment"
            value={environment.id}
            onchange={chooseEnvironment}
        >
            {#each environments as candidate (candidate.id)}
                <option value={candidate.id}>{candidate.name}</option>
            {/each}
        </select>
    {/snippet}

    <div class="grid gap-2" role="presentation" onkeydown={onDialogKeydown}>
        <input
            bind:this={pathInput}
            bind:value={typedPath}
            class="{inputClass} w-full font-mono text-xs"
            aria-label="Folder path"
            spellcheck="false"
            autocomplete="off"
            onkeydown={onPathKeydown}
        />

        <div
            bind:this={rows}
            class="h-80 overflow-auto rounded-md border border-border bg-background p-1"
            aria-busy={isLoading}
        >
            {#if listing?.parent}
                {@const parent = listing.parent}
                <button
                    class="flex h-6.5 w-full items-center gap-2 rounded-[5px] px-2 text-left text-muted-foreground hover:bg-accent hover:text-foreground focus:bg-secondary focus:text-foreground focus:outline-none"
                    onclick={() => goInto(parent)}
                    onkeydown={onRowKeydown}
                >
                    <CornerLeftUp size={14} />..
                </button>
            {/if}
            {#each listing?.workspaces ?? [] as workspace (workspace.path)}
                <button
                    class="flex h-6.5 w-full items-center gap-2 rounded-[5px] px-2 text-left hover:bg-accent focus:bg-secondary focus:outline-none"
                    title="Opens the folder it is in: {listing?.path}"
                    onclick={() => open()}
                    onkeydown={onRowKeydown}
                >
                    <Braces size={14} class="shrink-0 text-primary" />
                    <span class="min-w-0 truncate">{workspace.name}</span>
                    <span class="ml-auto flex shrink-0 items-center gap-1.5">
                        <span class="text-[11px] text-muted-foreground">opens {folderName(listing?.path)}</span>
                        <span class="rounded border border-primary px-1 font-mono text-[10px] text-primary">
                            workspace
                        </span>
                    </span>
                </button>
            {/each}
            {#each listing?.folders ?? [] as folder (folder.path)}
                <button
                    class="flex h-6.5 w-full items-center gap-2 rounded-[5px] px-2 text-left hover:bg-accent focus:bg-secondary focus:outline-none"
                    onclick={() => goInto(folder.path)}
                    onkeydown={onRowKeydown}
                >
                    <FolderIcon size={14} class="shrink-0 text-muted-foreground" />
                    <span class="min-w-0 truncate">{folder.name}</span>
                    <span class="ml-auto flex shrink-0 items-center gap-1.5">
                        {#if isOpenProject(folder.path)}
                            <span class="text-[11px] text-muted-foreground" title="Already in the sidebar">open</span>
                        {/if}
                        {#if folder.repository}
                            <span
                                class="rounded border border-primary px-1 font-mono text-[10px] text-primary"
                                title="A git repository"
                            >
                                git
                            </span>
                        {/if}
                    </span>
                </button>
            {:else}
                {#if listing !== null}
                    <p class="px-2 py-1.5 text-xs text-muted-foreground">No folders here</p>
                {:else if error !== null}
                    <p class="px-2 py-1.5 text-xs text-warning" role="alert">{error}</p>
                {:else if isLoading}
                    <p class="px-2 py-1.5 text-xs text-muted-foreground">Listing folders on {environment.name}…</p>
                {/if}
            {/each}
        </div>

        {#if error !== null && listing !== null}
            <p class="text-xs text-warning" role="alert">{error}</p>
        {/if}
    </div>

    {#snippet footer(close)}
        <label class="mr-auto flex items-center gap-2 text-xs text-muted-foreground">
            <input type="checkbox" class="accent-primary" checked={isShowingHidden} onchange={toggleHidden} />
            Show hidden folders
        </label>
        <Button variant="ghost" onclick={close}>Cancel</Button>
        <Button variant="primary" disabled={listing === null || isOpening} onclick={open}>
            Open <Shortcut keys={openShortcut} />
        </Button>
    {/snippet}
</Modal>
