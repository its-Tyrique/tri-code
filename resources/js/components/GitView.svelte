<script lang="ts">
    import DiffPane from '@/components/DiffPane.svelte';
    import Button from '@/components/ui/Button.svelte';
    import Modal from '@/components/ui/Modal.svelte';
    import {
        type Change,
        commit,
        discard,
        fetchGitStatus,
        type GitStatus,
        type Saved,
        sideLetter,
        splitPath,
        stage,
        undoDiscard,
        unstage,
    } from '@/lib/git';
    import { matchesShortcut, shortcutFor, shortcutLabel } from '@/lib/shortcuts';
    import { Minus, Plus, RefreshCw, Undo2, X } from '@lucide/svelte';
    import { untrack } from 'svelte';

    interface Props {
        windowId: number;
    }

    type Side = 'staged' | 'unstaged';

    let { windowId }: Props = $props();

    let status = $state<GitStatus | null>(null);
    let readError = $state<string | null>(null);
    let actionError = $state<string | null>(null);
    let isBusy = $state(false);
    let message = $state('');
    let selected = $state<{ list: Side; path: string } | null>(null);
    // The file waiting for the user to confirm its discard.
    let discarding = $state<Change | null>(null);
    // Discards that Undo can still put back, the latest last; they last while the Window is open.
    let undos = $state<Saved[]>([]);

    const staged = $derived(status?.changes.filter((change) => change.staged) ?? []);
    const unstaged = $derived(status?.changes.filter((change) => change.unstaged) ?? []);
    // The picked file while it is still in its list; once staged, committed or gone, nothing is.
    const selectedChange = $derived(
        selected && (selected.list === 'staged' ? staged : unstaged).find((change) => change.path === selected?.path),
    );
    const canCommit = $derived(staged.length > 0 && message.trim() !== '' && !isBusy);

    // Only the latest read lands, so a slow one can't put back what an action just changed...
    let reads = 0;

    async function refresh() {
        if (isBusy) return;
        const read = ++reads;
        try {
            const next = await fetchGitStatus(windowId);
            if (read !== reads) return;
            status = next;
            readError = null;
        } catch (failure) {
            if (read === reads) readError = messageOf(failure, 'The changes could not be read.');
        }
    }

    // Runs a git action, which answers with the status after it; a failure reads git again.
    async function act(action: () => Promise<GitStatus>): Promise<boolean> {
        isBusy = true;
        actionError = null;
        reads++;
        try {
            status = await action();
            readError = null;
            return true;
        } catch (failure) {
            actionError = messageOf(failure, 'git could not do that.');
            return false;
        } finally {
            isBusy = false;
            if (actionError) void refresh();
        }
    }

    async function discardChanges(path: string) {
        await act(async () => {
            const { status: after, saved } = await discard(windowId, path);
            undos = [...undos, saved];
            return after;
        });
    }

    async function undoLast() {
        const saved = undos.at(-1);
        if (!saved) return;
        if (await act(() => undoDiscard(windowId, saved))) undos = undos.slice(0, -1);
    }

    async function commitStaged() {
        if (!canCommit) return;
        if (await act(() => commit(windowId, message))) message = '';
    }

    function onMessageKeydown(event: KeyboardEvent) {
        if (!matchesShortcut(event, shortcutFor('commit'))) return;
        event.preventDefault();
        void commitStaged();
    }

    function messageOf(failure: unknown, fallback: string): string {
        return failure instanceof Error ? failure.message : fallback;
    }

    // Fresh while on screen: on open, every 10s, and when the app comes back to the front.
    $effect(() => {
        void windowId;
        untrack(() => void refresh());
        const timer = setInterval(() => {
            if (document.visibilityState === 'visible') void refresh();
        }, 10_000);
        return () => clearInterval(timer);
    });
</script>

<svelte:window onfocus={() => void refresh()} />

{#snippet row(change: Change, side: Side)}
    {@const { letter, tone } = sideLetter(change, side)}
    {@const { folder, name } = splitPath(change.path)}
    {@const isSelected = selected?.list === side && selected.path === change.path}
    <li class="group flex items-center gap-1 rounded-[5px] pr-0.5 hover:bg-accent {isSelected ? 'bg-secondary' : ''}">
        <button
            type="button"
            class="flex min-w-0 grow items-center gap-2 py-0.75 pl-1.5 text-left"
            title={change.from ? `${change.from} → ${change.path}` : change.path}
            onclick={() => (selected = { list: side, path: change.path })}
        >
            <span class="w-3.5 shrink-0 text-center font-mono text-[11px] font-bold {tone}">{letter}</span>
            <span class="min-w-0 truncate font-mono text-[11px] text-foreground">
                <span class="text-muted-foreground">{folder}</span>{name}
            </span>
        </button>
        {#if side === 'unstaged'}
            <button
                type="button"
                class="invisible grid size-5 shrink-0 place-items-center rounded text-muted-foreground group-hover:visible hover:bg-secondary hover:text-destructive focus-visible:visible"
                aria-label={`Discard ${change.path}`}
                title="Discard"
                disabled={isBusy}
                onclick={() => (discarding = change)}
            >
                <Undo2 size={14} />
            </button>
        {/if}
        <button
            type="button"
            class="invisible grid size-5 shrink-0 place-items-center rounded text-muted-foreground group-hover:visible hover:bg-secondary hover:text-foreground focus-visible:visible"
            aria-label={side === 'staged' ? `Unstage ${change.path}` : `Stage ${change.path}`}
            title={side === 'staged' ? 'Unstage' : 'Stage'}
            disabled={isBusy}
            onclick={() => act(() => (side === 'staged' ? unstage : stage)(windowId, [change.path]))}
        >
            {#if side === 'staged'}<Minus size={14} />{:else}<Plus size={14} />{/if}
        </button>
    </li>
{/snippet}

{#snippet section(title: string, changes: Change[], side: Side)}
    <div
        class="flex h-6 items-center gap-1.5 px-1 text-[11px] font-semibold tracking-[.06em] text-muted-foreground uppercase"
    >
        {title} · {changes.length}
        <button
            type="button"
            class="ml-auto font-normal tracking-normal normal-case hover:text-foreground disabled:opacity-50"
            disabled={isBusy}
            onclick={() => act(() => (side === 'staged' ? unstage : stage)(windowId))}
        >
            {side === 'staged' ? 'Unstage all' : 'Stage all'}
        </button>
    </div>
    <ul class="grid gap-px">
        {#each changes as change (change.path)}
            {@render row(change, side)}
        {/each}
    </ul>
{/snippet}

<div class="relative flex h-full flex-col text-xs">
    <div class="flex h-8.5 shrink-0 items-center gap-2 border-b border-border pr-2 pl-2.5">
        {#if status}
            <span class="min-w-0 truncate font-mono text-[11px] text-foreground">{status.branch}</span>
            {#if status.upstream}
                <span class="text-muted-foreground">→</span>
                <span class="rounded border border-border px-1.5 py-px font-mono text-[11px] text-muted-foreground">
                    {status.upstream}
                </span>
            {/if}
            {#if status.ahead > 0}
                <span class="text-muted-foreground tabular-nums" title="Commits to push">↑{status.ahead}</span>
            {/if}
            {#if status.behind > 0}
                <span class="text-warning tabular-nums" title="Commits to pull">↓{status.behind}</span>
            {/if}
            <span class="shrink-0 text-muted-foreground">{status.changes.length} changed</span>
        {/if}
        <button
            type="button"
            class="ml-auto grid size-5.5 shrink-0 place-items-center rounded text-muted-foreground hover:bg-accent hover:text-foreground"
            aria-label="Refresh"
            title="Refresh"
            disabled={isBusy}
            onclick={() => void refresh()}
        >
            <RefreshCw size={14} />
        </button>
    </div>

    {#if readError && !status}
        <p class="p-2.5 text-destructive">{readError}</p>
    {:else}
        <div class="grid min-h-0 grow grid-cols-[minmax(200px,300px)_1fr]">
            <div class="flex min-h-0 flex-col border-r border-border">
                <div class="grid gap-1.5 border-b border-border p-2">
                    <textarea
                        class="h-13.5 resize-none rounded border border-input bg-background px-2 py-1.5 text-xs text-foreground outline-none placeholder:text-muted-foreground/70 focus:border-primary"
                        placeholder="Message"
                        aria-label="Commit message"
                        bind:value={message}
                        onkeydown={onMessageKeydown}></textarea>
                    <div class="flex items-center gap-1.5">
                        <span class="grow text-[11px] text-muted-foreground">
                            {shortcutLabel(shortcutFor('commit'))} commits
                        </span>
                        <Button variant="primary" disabled={!canCommit} onclick={commitStaged}>
                            Commit
                            <span class="rounded-lg bg-primary-foreground/25 px-1.25 text-[10.5px] tabular-nums">
                                {staged.length}
                            </span>
                        </Button>
                    </div>
                    {#if actionError}
                        <p class="whitespace-pre-wrap text-destructive">{actionError}</p>
                    {/if}
                </div>
                <div class="min-h-0 grow overflow-auto px-1.5 py-1">
                    {#if readError}
                        <p class="px-1 py-1 text-destructive">{readError}</p>
                    {:else if status && status.changes.length === 0}
                        <p class="px-1 py-1 text-muted-foreground">Nothing has changed.</p>
                    {/if}
                    {#if staged.length > 0}
                        {@render section('Staged', staged, 'staged')}
                    {/if}
                    {#if unstaged.length > 0}
                        <div class={staged.length > 0 ? 'mt-1.5' : ''}>
                            {@render section('Changes', unstaged, 'unstaged')}
                        </div>
                    {/if}
                </div>
            </div>
            {#if selected && selectedChange && status}
                <DiffPane {windowId} change={selectedChange} list={selected.list} {status} />
            {:else}
                <div class="grid place-items-center p-4 text-muted-foreground">Select a file to see its diff.</div>
            {/if}
        </div>
    {/if}

    {#if undos.length > 0}
        {@const last = undos.at(-1)}
        <div
            class="absolute right-3 bottom-3 flex items-center gap-2.5 rounded-md bg-secondary py-1.5 pr-1.5 pl-2.5 shadow-[0_18px_50px_-12px_var(--shadow)]"
            role="status"
        >
            <span>Discarded <span class="font-mono text-[11px]">{last ? splitPath(last.path).name : ''}</span></span>
            <button
                type="button"
                class="text-primary hover:underline disabled:opacity-50"
                disabled={isBusy}
                onclick={undoLast}
            >
                Undo
            </button>
            <button
                type="button"
                class="grid size-5 place-items-center rounded text-muted-foreground hover:text-foreground"
                aria-label="Forget the discards"
                title="Dismiss"
                onclick={() => (undos = [])}
            >
                <X size={12} />
            </button>
        </div>
    {/if}
</div>

{#if discarding}
    {@const change = discarding}
    <Modal
        title="Discard the changes to {splitPath(change.path).name}?"
        width={420}
        onClose={() => (discarding = null)}
    >
        <p class="leading-normal text-muted-foreground">
            {change.code === '??' ? 'The file is deleted.' : 'Its changes are thrown away.'}
            Undo puts it back while this Window is open.
        </p>

        {#snippet footer(close)}
            <Button variant="ghost" onclick={close}>Cancel</Button>
            <Button
                variant="danger"
                onclick={() => {
                    close();
                    void discardChanges(change.path);
                }}
            >
                Discard
            </Button>
        {/snippet}
    </Modal>
{/if}
