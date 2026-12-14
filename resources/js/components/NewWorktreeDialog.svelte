<script lang="ts">
    import { router } from '@inertiajs/svelte';
    import { onMount } from 'svelte';
    import { SvelteSet } from 'svelte/reactivity';
    import Button from '@/components/ui/Button.svelte';
    import Modal from '@/components/ui/Modal.svelte';
    import { inputClass } from '@/lib/ui';
    import { fetchWorktreeForm, fullBranch, initialTicks, sizeLabel, type WorktreeForm } from '@/lib/worktrees';
    import type { Project } from '@/types/workspace';

    interface Props {
        /** The repo the Worktree is made from. */
        repo: Project;
        onClose: () => void;
    }

    let { repo, onClose }: Props = $props();

    let form = $state<WorktreeForm | null>(null);
    let loadError = $state<string | null>(null);
    let typed = $state('');
    let prefix = $state('');
    let setup = $state('');
    const ticked = new SvelteSet<string>();
    let isCreating = $state(false);
    let errors = $state<Record<string, string>>({});

    let branch = $derived(fullBranch(typed, prefix));
    // A branch the repo has is checked out; any other name is a new branch from HEAD...
    let isExisting = $derived(form?.branches.includes(typed.trim()) ?? false);

    onMount(async () => {
        try {
            const answer = await fetchWorktreeForm(repo.id);
            form = answer;
            prefix = answer.branchPrefix ?? '';
            setup = answer.setup ?? '';
            for (const path of initialTicks(answer)) ticked.add(path);
        } catch (error) {
            loadError = error instanceof Error ? error.message : 'The repo could not be read.';
        }
    });

    function toggle(path: string) {
        if (ticked.has(path)) ticked.delete(path);
        else ticked.add(path);
    }

    function create() {
        if (branch === '' || isCreating) return;
        isCreating = true;
        router.post(
            `/projects/${repo.id}/worktrees`,
            {
                branch: isExisting ? typed.trim() : branch,
                isNew: !isExisting,
                branchPrefix: prefix.trim() || null,
                setup: setup.trim() || null,
                copyIgnored: [...ticked],
            },
            {
                preserveScroll: true,
                onSuccess: () => onClose(),
                onError: (answer) => (errors = answer),
                onFinish: () => (isCreating = false),
            },
        );
    }
</script>

<Modal title="New worktree" width={520} {onClose}>
    {#if loadError}
        <p class="text-sm text-destructive">{loadError}</p>
    {:else if form === null}
        <p class="text-sm text-muted-foreground">Reading {repo.name}…</p>
    {:else}
        <form
            class="flex flex-col gap-4 text-sm"
            onsubmit={(event) => {
                event.preventDefault();
                create();
            }}
        >
            <label class="flex flex-col gap-1.5">
                <span class="text-xs text-muted-foreground">Branch</span>
                <!-- svelte-ignore a11y_autofocus -->
                <input class={inputClass} bind:value={typed} list="worktree-branches" autofocus spellcheck="false" />
                <datalist id="worktree-branches">
                    {#each form.branches as name (name)}<option value={name}></option>{/each}
                </datalist>
                <span class="text-xs text-muted-foreground">
                    {#if typed.trim() === ''}
                        A new branch from {repo.name}'s HEAD, or one it has.
                    {:else if isExisting}
                        Checks out <span class="font-mono">{typed.trim()}</span>.
                    {:else}
                        A new branch <span class="font-mono">{branch}</span> from HEAD.
                    {/if}
                </span>
                {#if errors.branch}<span class="text-xs text-destructive">{errors.branch}</span>{/if}
            </label>

            {#if form.copiedRepos}
                <p class="rounded-md bg-secondary px-2.5 py-2 text-xs text-muted-foreground">
                    {repo.name} isn't a repo, so it is copied, without node_modules and the like.
                    {#if form.copiedRepos.length > 0}
                        <span class="font-mono text-foreground">{form.copiedRepos.join(', ')}</span>
                        {form.copiedRepos.length === 1 ? 'is' : 'are'} checked out on the branch instead.
                    {/if}
                    Finish carries the copy's changes back.
                </p>
            {/if}

            <label class="flex flex-col gap-1.5">
                <span class="text-xs text-muted-foreground">Branch prefix</span>
                <input class="{inputClass} font-mono" bind:value={prefix} placeholder="waldo/" spellcheck="false" />
            </label>

            {#if form.ignored.length > 0}
                <fieldset class="flex flex-col gap-1.5">
                    <legend class="mb-1.5 text-xs text-muted-foreground">Copy ignored files</legend>
                    <div class="max-h-40 overflow-y-auto rounded-md border border-border p-1">
                        {#each form.ignored as file (file.path)}
                            <label class="flex items-center gap-2 rounded px-1.5 py-1 hover:bg-accent">
                                <input
                                    type="checkbox"
                                    class="accent-primary"
                                    checked={ticked.has(file.path)}
                                    onchange={() => toggle(file.path)}
                                />
                                <span class="min-w-0 grow truncate font-mono text-xs">{file.path}</span>
                                <span class="shrink-0 text-xs text-muted-foreground">{sizeLabel(file.size)}</span>
                            </label>
                        {/each}
                    </div>
                    {#if errors.copyIgnored}<span class="text-xs text-destructive">{errors.copyIgnored}</span>{/if}
                </fieldset>
            {/if}

            <label class="flex flex-col gap-1.5">
                <span class="text-xs text-muted-foreground">Setup, run once in the new checkout</span>
                <textarea
                    class="{inputClass} h-20 resize-y py-1.5 font-mono text-xs"
                    bind:value={setup}
                    placeholder={'bun install\ncp {repo}/.dev/local.conf.json {worktree}/.dev/'}
                    spellcheck="false"></textarea>
                <span class="text-xs text-muted-foreground">
                    <span class="font-mono">{'{repo}'}</span>, <span class="font-mono">{'{worktree}'}</span> and
                    <span class="font-mono">{'{branch}'}</span> are filled in. It stops at the first line that fails.
                </span>
            </label>
        </form>
    {/if}

    {#snippet footer(close)}
        <Button variant="ghost" onclick={close}>Cancel</Button>
        <Button variant="primary" disabled={form === null || branch === '' || isCreating} onclick={create}>
            {isCreating ? 'Creating…' : 'Create'}
        </Button>
    {/snippet}
</Modal>
