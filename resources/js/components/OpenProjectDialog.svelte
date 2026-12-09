<script lang="ts">
    import { onMount, tick } from 'svelte';
    import { router } from '@inertiajs/svelte';
    import type { Environment } from '@/types/workspace';

    interface Props {
        environments: Environment[];
        onClose: () => void;
    }

    interface Folder {
        name: string;
        path: string;
    }

    /** The folder being browsed, as the folder listing endpoint returns it. */
    interface FolderListing {
        path: string;
        parent: string | null;
        folders: Folder[];
    }

    let { environments, onClose }: Props = $props();

    /** The Environment chosen in the dialog; Local until another is picked. */
    let chosenEnvironmentId = $state<number | null>(null);
    const environment = $derived(
        environments.find((candidate) => candidate.id === chosenEnvironmentId) ??
            environments.find((candidate) => candidate.destination === null) ??
            environments[0],
    );

    let dialog: HTMLDialogElement;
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
        dialog.showModal();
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

    function toggleHidden() {
        isShowingHidden = !isShowingHidden;
        if (listing !== null) void browse(listing.path);
    }

    function onDialogKeydown(event: KeyboardEvent) {
        if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) {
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

<dialog
    bind:this={dialog}
    class="m-auto w-130 max-w-[calc(100%-2rem)] rounded-lg border border-border bg-card p-0 text-[13px] text-foreground shadow-2xl backdrop:bg-black/50"
    aria-labelledby="open-project-title"
    onclose={onClose}
    onkeydown={onDialogKeydown}
>
    <div class="flex h-10 items-center gap-2 border-b border-border px-3.5">
        <h2 id="open-project-title" class="text-xs font-semibold tracking-wide text-muted-foreground">Open project</h2>
        <select
            class="ml-auto h-6 rounded-md border border-border bg-canvas px-1.5 text-xs text-foreground outline-none focus:border-primary"
            aria-label="Environment"
            value={environment.id}
            onchange={chooseEnvironment}
        >
            {#each environments as candidate (candidate.id)}
                <option value={candidate.id}>{candidate.name}</option>
            {/each}
        </select>
    </div>

    <div class="grid gap-2 p-3">
        <input
            bind:this={pathInput}
            bind:value={typedPath}
            class="h-8 w-full rounded-md border border-border bg-canvas px-2.5 font-mono text-xs text-foreground outline-none focus:border-primary"
            aria-label="Folder path"
            spellcheck="false"
            autocomplete="off"
            onkeydown={onPathKeydown}
        />

        <div
            bind:this={rows}
            class="h-72 overflow-auto rounded-md border border-border bg-canvas p-1"
            aria-busy={isLoading}
        >
            {#if listing?.parent}
                {@const parent = listing.parent}
                <button
                    class="flex h-7 w-full items-center gap-2 rounded-md px-2 text-left text-muted-foreground hover:bg-accent hover:text-foreground focus:bg-primary/16 focus:text-foreground focus:outline-none"
                    onclick={() => goInto(parent)}
                    onkeydown={onRowKeydown}
                >
                    <span class="w-4 text-center">↑</span>..
                </button>
            {/if}
            {#each listing?.folders ?? [] as folder (folder.path)}
                <button
                    class="flex h-7 w-full items-center gap-2 rounded-md px-2 text-left hover:bg-accent focus:bg-primary/16 focus:outline-none"
                    onclick={() => goInto(folder.path)}
                    onkeydown={onRowKeydown}
                >
                    <span class="w-4 text-center text-muted-foreground">▸</span>
                    <span class="min-w-0 truncate">{folder.name}</span>
                </button>
            {:else}
                {#if listing !== null}
                    <p class="px-2 py-1.5 text-xs text-muted-foreground">No folders here</p>
                {:else if error !== null}
                    <p class="px-2 py-1.5 text-xs text-destructive" role="alert">{error}</p>
                {:else if isLoading}
                    <p class="px-2 py-1.5 text-xs text-muted-foreground">Listing folders on {environment.name}…</p>
                {/if}
            {/each}
        </div>

        {#if error !== null && listing !== null}
            <p class="text-xs text-destructive" role="alert">{error}</p>
        {/if}
    </div>

    <div class="flex items-center gap-2 border-t border-border px-3 py-2.5">
        <label class="flex items-center gap-2 text-xs text-muted-foreground">
            <input type="checkbox" class="accent-primary" checked={isShowingHidden} onchange={toggleHidden} />
            Show hidden folders
        </label>
        <button
            class="ml-auto h-7.5 rounded-md px-3 text-muted-foreground hover:bg-accent hover:text-foreground"
            onclick={() => dialog.close()}
        >
            Cancel
        </button>
        <button
            class="h-7.5 rounded-md bg-primary px-3 font-medium text-background hover:opacity-90 disabled:opacity-50"
            disabled={listing === null || isOpening}
            onclick={open}
        >
            Open
        </button>
    </div>
</dialog>
