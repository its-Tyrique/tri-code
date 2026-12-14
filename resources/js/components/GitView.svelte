<script lang="ts">
    import DiffPane from '@/components/DiffPane.svelte';
    import PullRequestDrawer from '@/components/PullRequestDrawer.svelte';
    import PushDrawer from '@/components/PushDrawer.svelte';
    import Button from '@/components/ui/Button.svelte';
    import Modal from '@/components/ui/Modal.svelte';
    import {
        abortOperation,
        type Change,
        commit,
        continueOperation,
        discard,
        fetchGitStatus,
        fetchPullRequest,
        fetchUpstream,
        type GitStatus,
        isChecking,
        nextStep,
        pull,
        type MergeMethod,
        type PullRequest,
        type PullRequestAnswer,
        type PullMode,
        push,
        type Saved,
        savedPullOptions,
        savePullOptions,
        sideLetter,
        splitPath,
        stage,
        undoDiscard,
        unstage,
    } from '@/lib/git';
    import { matchesShortcut, shortcutFor, shortcutLabel } from '@/lib/shortcuts';
    import {
        ArrowDown,
        ArrowUp,
        Check,
        ChevronDown,
        GitMerge,
        GitPullRequest,
        Minus,
        Plus,
        RefreshCw,
        Undo2,
        X,
    } from '@lucide/svelte';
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
    let pullOptions = $state(savedPullOptions());
    let isPullMenuOpen = $state(false);
    let isPushOpen = $state(false);
    // The network step under way, for its label.
    let working = $state<'pull' | 'push' | null>(null);
    // The branch's pull request: undefined until gh has been asked, null when it has none.
    let pullRequest = $state<PullRequest | null | undefined>(undefined);
    let mergeMethod = $state<MergeMethod>('merge');
    let isPullRequestOpen = $state(false);
    let pullRequestError = $state<string | null>(null);

    const staged = $derived(status?.changes.filter((change) => change.staged) ?? []);
    const unstaged = $derived(status?.changes.filter((change) => change.unstaged) ?? []);
    // The picked file while it is still in its list; once staged, committed or gone, nothing is.
    const selectedChange = $derived(
        selected && (selected.list === 'staged' ? staged : unstaged).find((change) => change.path === selected?.path),
    );
    const conflicts = $derived(status?.changes.filter((change) => change.conflicted) ?? []);
    const step = $derived(status ? nextStep(status, pullRequest) : null);
    const isDetached = $derived(status?.branch === 'HEAD (detached)');
    const pullModes: [PullMode, string][] = [
        ['rebase', 'Rebase'],
        ['merge', 'Merge'],
        ['fast_forward_only', 'Fast-forward only'],
    ];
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

    async function pullNow() {
        working = 'pull';
        await act(() => pull(windowId, pullOptions));
        working = null;
    }

    async function pushTo(remote?: string) {
        working = 'push';
        if (await act(() => push(windowId, remote))) isPushOpen = false;
        working = null;
        void readPullRequest();
    }

    // gh is slower than git and goes to GitHub: read the pull request on open, on focus, after a
    // push, when the branch changes, and every 15s only while a check is still running...
    let pullRequestReads = 0;
    let pullRequestBranch: string | null = null;

    async function readPullRequest() {
        const read = ++pullRequestReads;
        try {
            const next = await fetchPullRequest(windowId);
            if (read !== pullRequestReads) return;
            pullRequest = next.pullRequest;
            mergeMethod = next.mergeMethod;
            pullRequestError = null;
        } catch (failure) {
            // No gh, not signed in, or offline: the step says why and stays as it was.
            if (read === pullRequestReads) pullRequestError = messageOf(failure, 'gh could not be asked.');
        }
    }

    // Creating or merging answers with the pull request after; a merge may delete the branch and
    // switch to the base, so git is read again too...
    function onPullRequestAnswer(answer: PullRequestAnswer) {
        pullRequestReads++;
        pullRequest = answer.pullRequest;
        mergeMethod = answer.mergeMethod;
        if (answer.pullRequest?.state === 'merged') {
            isPullRequestOpen = false;
            void refresh();
        }
    }

    function openPullRequestDrawer() {
        isPushOpen = false;
        isPullRequestOpen = true;
    }

    $effect(() => {
        const branch = status?.branch ?? null;
        if (branch === null || branch === pullRequestBranch) return;
        pullRequestBranch = branch;
        untrack(() => {
            pullRequest = undefined;
            void readPullRequest();
        });
    });

    $effect(() => {
        if (!isChecking(pullRequest)) return;
        const timer = setInterval(() => {
            if (document.visibilityState === 'visible') void readPullRequest();
        }, 15_000);
        return () => clearInterval(timer);
    });

    function onPushClick() {
        if (status?.upstream) void pushTo();
        else isPushOpen = true;
    }

    function choosePull(change: Partial<typeof pullOptions>) {
        pullOptions = { ...pullOptions, ...change };
        savePullOptions(pullOptions);
    }

    // The count to pull is only as fresh as the last fetch: fetch on open, on focus, and each minute...
    let fetchedAt = 0;

    async function fetchQuietly() {
        if (isBusy || Date.now() - fetchedAt < 60_000) return;
        fetchedAt = Date.now();
        const read = ++reads;
        try {
            const next = await fetchUpstream(windowId);
            if (read === reads) status = next;
        } catch {
            // No remote, or offline: the count stays as it was.
        }
    }

    function onWindowPointerDown(event: PointerEvent) {
        if (!(event.target instanceof Element && event.target.closest('[data-pull-menu]'))) isPullMenuOpen = false;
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
        untrack(() => void refresh().then(fetchQuietly));
        const timer = setInterval(() => {
            if (document.visibilityState === 'visible') void refresh().then(fetchQuietly);
        }, 10_000);
        return () => clearInterval(timer);
    });
</script>

<svelte:window
    onfocus={() => {
        void refresh().then(fetchQuietly);
        void readPullRequest();
    }}
    onpointerdown={onWindowPointerDown}
/>

{#snippet stepButton(kind: 'pull' | 'push', count: number, disabled: boolean, onclick: () => void)}
    {@const isNext = step === kind}
    <button
        type="button"
        class="flex items-center gap-1.25 rounded px-2.25 py-0.75 disabled:opacity-50 {isNext
            ? 'bg-primary font-semibold text-primary-foreground'
            : 'text-muted-foreground hover:bg-accent hover:text-foreground'}"
        {disabled}
        {onclick}
    >
        {#if kind === 'pull'}<ArrowDown size={12} />{:else}<ArrowUp size={12} />{/if}
        {#if working === kind}
            {kind === 'pull' ? 'Pulling…' : 'Pushing…'}
        {:else}
            {kind === 'pull' ? 'Pull' : 'Push'}
        {/if}
        {#if count > 0}
            <span
                class="rounded-lg px-1.25 text-[10.5px] tabular-nums {isNext
                    ? 'bg-primary-foreground/25'
                    : 'bg-secondary text-foreground'}"
            >
                {count}
            </span>
        {/if}
    </button>
{/snippet}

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
            {:else if !isDetached}
                <span class="shrink-0 text-muted-foreground">no upstream yet</span>
            {/if}
            <span class="shrink-0 text-muted-foreground">{status.changes.length} changed</span>
            <span class="grow"></span>
            <div class="flex shrink-0 items-center gap-0.5">
                <div class="relative flex items-center" data-pull-menu>
                    {@render stepButton(
                        'pull',
                        status.behind,
                        isBusy || !status.upstream || status.operation !== null,
                        () => void pullNow(),
                    )}
                    <button
                        type="button"
                        class="grid size-5 place-items-center rounded text-muted-foreground hover:bg-accent hover:text-foreground"
                        aria-label="How to pull"
                        aria-expanded={isPullMenuOpen}
                        onclick={() => (isPullMenuOpen = !isPullMenuOpen)}
                    >
                        <ChevronDown size={12} />
                    </button>
                    {#if isPullMenuOpen}
                        <div
                            class="absolute top-full right-0 z-20 mt-1 min-w-48 rounded-lg border border-border bg-popover p-1 shadow-[0_18px_50px_-12px_var(--shadow)]"
                            role="menu"
                        >
                            {#each pullModes as [mode, label] (mode)}
                                <button
                                    type="button"
                                    role="menuitemradio"
                                    aria-checked={pullOptions.mode === mode}
                                    class="flex w-full items-center gap-2 rounded-[5px] px-2 py-1.25 text-left text-[12.5px] text-muted-foreground hover:bg-accent hover:text-foreground"
                                    onclick={() => choosePull({ mode })}
                                >
                                    <span class="w-3.5">
                                        {#if pullOptions.mode === mode}<Check size={14} />{/if}
                                    </span>
                                    {label}
                                </button>
                            {/each}
                            <div class="my-1 border-t border-border"></div>
                            <button
                                type="button"
                                role="menuitemcheckbox"
                                aria-checked={pullOptions.autostash}
                                class="flex w-full items-center gap-2 rounded-[5px] px-2 py-1.25 text-left text-[12.5px] text-muted-foreground hover:bg-accent hover:text-foreground"
                                onclick={() => choosePull({ autostash: !pullOptions.autostash })}
                            >
                                <span class="w-3.5">
                                    {#if pullOptions.autostash}<Check size={14} />{/if}
                                </span>
                                Autostash
                            </button>
                        </div>
                    {/if}
                </div>
                <span class="text-border">›</span>
                {@render stepButton(
                    'push',
                    status.ahead,
                    isBusy || isDetached || status.operation !== null,
                    onPushClick,
                )}
                <span class="text-border">›</span>
                <button
                    type="button"
                    class="flex items-center gap-1.25 rounded px-2.25 py-0.75 disabled:opacity-50 {step === 'pr'
                        ? 'bg-primary font-semibold text-primary-foreground'
                        : 'text-muted-foreground hover:bg-accent hover:text-foreground'}"
                    disabled={isDetached || !status.upstream || pullRequest === undefined}
                    title={pullRequestError ?? (pullRequest === undefined ? 'Asking gh…' : undefined)}
                    onclick={openPullRequestDrawer}
                >
                    <GitPullRequest size={12} />
                    {pullRequest?.state === 'open' ? `#${pullRequest.number}` : 'PR'}
                    {#if pullRequest?.state === 'open' && pullRequest.checks.length > 0}
                        {@const failed = pullRequest.checks.some((check) => check.outcome === 'failed')}
                        <span
                            class="size-1.5 rounded-full {failed
                                ? 'bg-destructive'
                                : isChecking(pullRequest)
                                  ? 'bg-warning'
                                  : 'bg-success'}"
                        ></span>
                    {/if}
                </button>
                {#if pullRequest?.state === 'open'}
                    <span class="text-border">›</span>
                    <button
                        type="button"
                        class="flex items-center gap-1.25 rounded px-2.25 py-0.75 {step === 'merge'
                            ? 'bg-primary font-semibold text-primary-foreground'
                            : 'text-muted-foreground hover:bg-accent hover:text-foreground'}"
                        onclick={openPullRequestDrawer}
                    >
                        <GitMerge size={12} />
                        Merge
                    </button>
                {/if}
            </div>
        {/if}
        <button
            type="button"
            class="grid size-5.5 shrink-0 place-items-center rounded text-muted-foreground hover:bg-accent hover:text-foreground"
            aria-label="Refresh"
            title="Refresh"
            disabled={isBusy}
            onclick={() => void refresh()}
        >
            <RefreshCw size={14} />
        </button>
    </div>

    {#if status?.operation}
        <div class="flex shrink-0 items-center gap-2 border-b border-border bg-warning/10 px-2.5 py-1.5 text-warning">
            <span class="grow">
                A {status.operation} stopped on a conflict{conflicts.length > 0
                    ? ` in ${conflicts.length} ${conflicts.length === 1 ? 'file' : 'files'}`
                    : ''}. Resolve, stage, then continue.
            </span>
            <Button variant="ghost" disabled={isBusy} onclick={() => act(() => abortOperation(windowId))}>Abort</Button>
            <Button
                variant="primary"
                disabled={isBusy || conflicts.length > 0}
                onclick={() => act(() => continueOperation(windowId))}
            >
                Continue
            </Button>
        </div>
    {/if}

    {#if readError && !status}
        <p class="p-2.5 text-destructive">{readError}</p>
    {:else}
        <div class="relative grid min-h-0 grow grid-cols-[minmax(200px,300px)_1fr]">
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
                    {#if conflicts.length > 0}
                        <div
                            class="flex h-6 items-center px-1 text-[11px] font-semibold tracking-[.06em] text-muted-foreground uppercase"
                        >
                            Conflicts · {conflicts.length}
                        </div>
                        <ul class="mb-1.5 grid gap-px">
                            {#each conflicts as change (change.path)}
                                {@const { folder, name } = splitPath(change.path)}
                                <li
                                    class="group flex items-center gap-2 rounded-[5px] py-0.75 pr-0.5 pl-1.5 hover:bg-accent"
                                >
                                    <span
                                        class="w-3.5 shrink-0 text-center font-mono text-[11px] font-bold text-destructive"
                                    >
                                        !
                                    </span>
                                    <span class="min-w-0 grow truncate font-mono text-[11px] text-foreground">
                                        <span class="text-muted-foreground">{folder}</span>{name}
                                    </span>
                                    <button
                                        type="button"
                                        class="invisible grid size-5 shrink-0 place-items-center rounded text-muted-foreground group-hover:visible hover:bg-secondary hover:text-foreground focus-visible:visible"
                                        aria-label={`Mark ${change.path} resolved`}
                                        title="Stage as resolved"
                                        disabled={isBusy}
                                        onclick={() => act(() => stage(windowId, [change.path]))}
                                    >
                                        <Plus size={14} />
                                    </button>
                                </li>
                            {/each}
                        </ul>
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
            {#if isPushOpen && status}
                <PushDrawer
                    {windowId}
                    branch={status.branch}
                    isBusy={working === 'push'}
                    onPush={(remote) => void pushTo(remote)}
                    onClose={() => (isPushOpen = false)}
                />
            {/if}
            {#if isPullRequestOpen && status && pullRequest !== undefined}
                <PullRequestDrawer
                    {windowId}
                    branch={status.branch}
                    {pullRequest}
                    {mergeMethod}
                    onAnswer={onPullRequestAnswer}
                    onClose={() => (isPullRequestOpen = false)}
                />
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
