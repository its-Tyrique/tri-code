<script lang="ts">
    import Button from '@/components/ui/Button.svelte';
    import {
        type CheckRun,
        chooseRepo,
        createPullRequest,
        fetchPullRequestForm,
        isChecking,
        type MergeMethod,
        mergePullRequest,
        openPullRequest,
        type PullRequest,
        type PullRequestAnswer,
        type PullRequestForm,
    } from '@/lib/git';
    import { X } from '@lucide/svelte';

    interface Props {
        windowId: number;
        branch: string;
        /** The branch's pull request; an open one is shown, otherwise the drawer opens a new one. */
        pullRequest: PullRequest | null;
        /** How the Project merged its last pull request. */
        mergeMethod: MergeMethod;
        /** gh answered with the pull request after creating or merging it. */
        onAnswer: (answer: PullRequestAnswer) => void;
        onClose: () => void;
    }

    let { windowId, branch, pullRequest, mergeMethod, onAnswer, onClose }: Props = $props();

    const isOpen = $derived(pullRequest?.state === 'open');

    let form = $state<PullRequestForm | null>(null);
    let picked = $state<string | null>(null);
    let title = $state('');
    let body = $state('');
    let base = $state('');
    let draft = $state(false);
    let isBusy = $state(false);
    let error = $state<string | null>(null);
    // The way the merge goes: the Project's last, until another is picked here...
    let pickedMethod = $state<MergeMethod | null>(null);
    const method = $derived(pickedMethod ?? mergeMethod);
    let deleteBranch = $state(true);
    const methods: [MergeMethod, string][] = [
        ['merge', 'Merge commit'],
        ['squash', 'Squash'],
        ['rebase', 'Rebase'],
    ];
    const mergeBlocker = $derived(
        pullRequest?.isDraft
            ? 'A draft pull request can’t be merged.'
            : pullRequest?.mergeable === 'conflicting'
              ? 'It has conflicts with its base.'
              : null,
    );

    const canCreate = $derived(form?.repo && title.trim() !== '' && base.trim() !== '' && !isBusy);

    $effect(() => {
        if (isOpen || form) return;
        fetchPullRequestForm(windowId).then(fill, fail);
    });

    function fill(next: PullRequestForm) {
        form = next;
        picked = next.repo ?? next.repos[0] ?? null;
        if (title === '') title = next.title;
        if (base === '') base = next.base ?? '';
    }

    function fail(failure: unknown) {
        error = failure instanceof Error ? failure.message : 'gh could not do that.';
    }

    async function run(action: () => Promise<void>) {
        isBusy = true;
        error = null;
        try {
            await action();
        } catch (failure) {
            fail(failure);
        } finally {
            isBusy = false;
        }
    }

    function saveRepo() {
        const repo = picked;
        if (repo) void run(async () => fill(await chooseRepo(windowId, repo)));
    }

    function create() {
        if (!canCreate) return;
        void run(async () => onAnswer(await createPullRequest(windowId, { title, body, base, draft })));
    }

    function merge() {
        if (mergeBlocker) return;
        void run(async () => onAnswer(await mergePullRequest(windowId, { method, deleteBranch })));
    }

    function openInBrowser() {
        void run(() => openPullRequest(windowId));
    }

    function onKeydown(event: KeyboardEvent) {
        if (event.key === 'Escape') onClose();
    }

    const dots: Record<CheckRun['outcome'], string> = {
        passed: 'bg-success',
        failed: 'bg-destructive',
        pending: 'bg-warning',
        skipped: 'bg-muted-foreground',
    };
</script>

<svelte:window onkeydown={onKeydown} />

{#snippet label(text: string)}
    <span class="text-[11px] font-semibold tracking-[.06em] text-muted-foreground uppercase">{text}</span>
{/snippet}

<div
    class="absolute inset-y-0 right-0 z-10 flex w-105 max-w-full flex-col border-l border-border bg-popover shadow-[-18px_0_50px_-12px_var(--shadow)]"
    role="dialog"
    aria-label={isOpen && pullRequest ? `Pull request #${pullRequest.number}` : 'Open a pull request'}
>
    <div class="flex h-8 shrink-0 items-center border-b border-border pr-2 pl-3 font-semibold">
        <span class="min-w-0 truncate">
            {#if isOpen && pullRequest}
                #{pullRequest.number} {pullRequest.title}
            {:else if form && !form.repo}
                Which repo gets the PR?
            {:else}
                Open a pull request
            {/if}
        </span>
        <button
            type="button"
            class="ml-auto grid size-5.5 place-items-center rounded text-muted-foreground hover:bg-accent hover:text-foreground"
            aria-label="Close"
            onclick={onClose}
        >
            <X size={14} />
        </button>
    </div>

    <div class="grid min-h-0 content-start gap-2.5 overflow-auto p-3">
        {#if isOpen && pullRequest}
            <div class="font-mono text-[11px] text-muted-foreground">
                {pullRequest.isDraft ? 'draft' : 'open'} · into {pullRequest.base}{pullRequest.mergeable ===
                'conflicting'
                    ? ' · has conflicts'
                    : ''}
            </div>
            {@render label('Checks')}
            {#if pullRequest.checks.length === 0}
                <span class="text-muted-foreground">No checks run on this pull request.</span>
            {/if}
            {#each pullRequest.checks as check, index (`${check.name}-${index}`)}
                <div class="flex items-center gap-2">
                    <span class="size-2 shrink-0 rounded-full {dots[check.outcome]}"></span>
                    <span class="min-w-0 truncate">{check.name}</span>
                    <span class="ml-auto shrink-0 text-muted-foreground">
                        {check.outcome === 'pending' ? 'running · read every 15s' : check.outcome}
                    </span>
                </div>
            {/each}
            {#if !isChecking(pullRequest) && pullRequest.checks.length > 0}
                <span class="text-muted-foreground">Every check is done.</span>
            {/if}
            {@render label('Merge with')}
            <div class="grid gap-0.5" role="radiogroup" aria-label="Merge with">
                {#each methods as [value, name] (value)}
                    <button
                        type="button"
                        role="radio"
                        aria-checked={method === value}
                        class="flex items-center gap-2 rounded-[5px] px-2 py-1.25 text-left {method === value
                            ? 'bg-secondary'
                            : 'hover:bg-accent'}"
                        onclick={() => (pickedMethod = value)}
                    >
                        <span
                            class="size-2.5 shrink-0 rounded-full border {method === value
                                ? 'border-[3px] border-primary'
                                : 'border-muted-foreground'}"
                        ></span>
                        {name}
                        {#if value === mergeMethod}
                            <span class="ml-auto text-muted-foreground">last used here</span>
                        {/if}
                    </button>
                {/each}
            </div>
            <label class="flex items-center gap-2">
                <input type="checkbox" class="accent-primary" bind:checked={deleteBranch} />
                Delete the branch
            </label>
            {#if mergeBlocker}
                <span class="text-muted-foreground">{mergeBlocker}</span>
            {/if}
        {:else if !form && !error}
            <span class="text-muted-foreground">Asking gh…</span>
        {:else if form && !form.repo}
            <span class="text-muted-foreground">
                gh has no default repo here. Pick one; it's saved with <span class="font-mono text-[11px]">
                    gh repo set-default
                </span>.
            </span>
            {#if form.repos.length === 0}
                <span class="text-muted-foreground">No remote here is on GitHub.</span>
            {/if}
            <div class="grid gap-0.5" role="radiogroup" aria-label="Repo">
                {#each form.repos as repo (repo)}
                    <button
                        type="button"
                        role="radio"
                        aria-checked={picked === repo}
                        class="flex items-center gap-2 rounded-[5px] px-2 py-1.25 text-left {picked === repo
                            ? 'bg-secondary'
                            : 'hover:bg-accent'}"
                        onclick={() => (picked = repo)}
                    >
                        <span
                            class="size-2.5 shrink-0 rounded-full border {picked === repo
                                ? 'border-[3px] border-primary'
                                : 'border-muted-foreground'}"
                        ></span>
                        <span class="font-mono text-[11px] text-foreground">{repo}</span>
                    </button>
                {/each}
            </div>
        {:else if form}
            <div class="truncate font-mono text-[11px] text-muted-foreground">
                <b class="text-foreground">{form.repo}</b> ← {branch}
            </div>
            {#if pullRequest}
                <span class="text-muted-foreground">#{pullRequest.number} was {pullRequest.state}.</span>
            {/if}
            {@render label('Title')}
            <input
                class="rounded border border-input bg-background px-2 py-1.5 text-xs text-foreground outline-none focus:border-primary"
                aria-label="Title"
                bind:value={title}
            />
            {@render label('Body')}
            <textarea
                class="h-32 resize-none rounded border border-input bg-background px-2 py-1.5 text-xs text-foreground outline-none placeholder:text-muted-foreground/70 focus:border-primary"
                placeholder="What changed and why…"
                aria-label="Body"
                bind:value={body}></textarea>
            {@render label('Base')}
            <input
                class="rounded border border-input bg-background px-2 py-1.5 font-mono text-[11px] text-foreground outline-none focus:border-primary"
                aria-label="Base"
                bind:value={base}
            />
            <label class="flex items-center gap-2">
                <input type="checkbox" class="accent-primary" bind:checked={draft} />
                Draft
            </label>
        {/if}
        {#if error}
            <p class="text-destructive">{error}</p>
        {/if}
    </div>

    <div class="mt-auto flex justify-end gap-2 border-t border-border px-3 py-2.5">
        {#if isOpen}
            <Button variant="ghost" disabled={isBusy} onclick={openInBrowser}>Open on GitHub</Button>
            <Button variant="primary" disabled={isBusy || mergeBlocker !== null} onclick={merge}>
                {isBusy ? 'Merging…' : 'Merge'}
            </Button>
        {:else if form && !form.repo}
            <Button variant="ghost" onclick={onClose}>Cancel</Button>
            <Button variant="primary" disabled={!picked || isBusy} onclick={saveRepo}>Use this repo</Button>
        {:else}
            <Button variant="ghost" onclick={onClose}>Cancel</Button>
            <Button variant="primary" disabled={!canCreate} onclick={create}>
                {isBusy ? 'Opening…' : 'Create PR'}
            </Button>
        {/if}
    </div>
</div>
