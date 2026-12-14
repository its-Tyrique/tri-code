<script lang="ts">
    import { router } from '@inertiajs/svelte';
    import { onMount } from 'svelte';
    import Button from '@/components/ui/Button.svelte';
    import Modal from '@/components/ui/Modal.svelte';
    import { fetchFinishPreview, finishedMessage, finishWorktree, type FinishPreview } from '@/lib/worktrees';
    import type { Project } from '@/types/workspace';

    interface Props {
        worktree: Project;
        /** What the sidebar calls it. */
        label: string;
        onClose: () => void;
    }

    let { worktree, label, onClose }: Props = $props();

    let preview = $state<FinishPreview | null>(null);
    let error = $state<string | null>(null);
    let done = $state<string | null>(null);
    let isFinishing = $state(false);
    // A Folder Copy's conflicting files, by path: which side wins. Finish waits until each is picked...
    let winners = $state<Record<string, 'copy' | 'folder'>>({});
    let conflicts = $derived(preview?.changes?.conflicts ?? []);
    let isPicked = $derived(conflicts.every((path) => winners[path]));

    onMount(async () => {
        try {
            preview = await fetchFinishPreview(worktree.id);
        } catch (failure) {
            error = failure instanceof Error ? failure.message : 'The worktree could not be read.';
        }
    });

    async function finish() {
        if (preview === null || isFinishing) return;
        isFinishing = true;
        error = null;
        try {
            const copyWins = conflicts.filter((path) => winners[path] === 'copy');
            const finished = await finishWorktree(worktree.id, preview.uncommitted.length > 0, copyWins);
            router.reload({ only: ['environments'] });
            done = finishedMessage(finished);
            if (done === null) onClose();
        } catch (failure) {
            error = failure instanceof Error ? failure.message : 'The worktree could not be finished.';
        } finally {
            isFinishing = false;
        }
    }
</script>

<Modal title="Finish {label}" width={460} {onClose}>
    <div class="flex flex-col gap-3 text-sm">
        {#if done}
            <p>{done}</p>
        {:else if preview === null && error === null}
            <p class="text-muted-foreground">Reading {label}…</p>
        {:else if preview}
            {#if preview.isMissing}
                <p>Its folder is gone already. Finishing forgets it here and in git.</p>
            {:else if preview.changes}
                <p class="text-muted-foreground">
                    Carries the copy's changes back to its folder, then deletes
                    <span class="font-mono text-foreground">{worktree.path}</span>. Each nested repo's
                    <span class="font-mono text-foreground">{preview.branch}</span> is deleted if it is merged.
                </p>
                {#if preview.changes.changed.length + preview.changes.deleted.length > 0}
                    <ul class="max-h-32 overflow-y-auto rounded-md border border-border p-2 font-mono text-xs">
                        {#each preview.changes.changed as path (path)}<li class="truncate">↩ {path}</li>{/each}
                        {#each preview.changes.deleted as path (path)}
                            <li class="truncate text-muted-foreground line-through">{path}</li>
                        {/each}
                    </ul>
                {:else}
                    <p class="text-muted-foreground">Nothing changed in the copy.</p>
                {/if}
                {#if conflicts.length > 0}
                    <div class="flex flex-col gap-1.5">
                        <p class="text-warning">Changed in both. Pick which version wins; nothing is merged:</p>
                        {#each conflicts as path (path)}
                            <div class="flex items-center gap-2 text-xs">
                                <span class="min-w-0 grow truncate font-mono">{path}</span>
                                {#each [['folder', 'The folder’s'], ['copy', 'The copy’s']] as const as [side, name] (side)}
                                    <label class="flex items-center gap-1">
                                        <input
                                            type="radio"
                                            class="accent-primary"
                                            name="winner-{path}"
                                            checked={winners[path] === side}
                                            onchange={() => (winners[path] = side)}
                                        />
                                        {name}
                                    </label>
                                {/each}
                            </div>
                        {/each}
                    </div>
                {/if}
            {:else}
                <p class="text-muted-foreground">
                    Removes <span class="font-mono text-foreground">{worktree.path}</span> and closes its windows.
                    {#if preview.branch}
                        <span class="font-mono text-foreground">{preview.branch}</span> is deleted if it is merged, and kept
                        if not.
                    {/if}
                </p>
            {/if}
            {#if preview.uncommitted.length > 0}
                <div class="flex flex-col gap-1.5">
                    <p class="text-warning">These uncommitted changes will be lost:</p>
                    <ul class="max-h-36 overflow-y-auto rounded-md border border-border p-2 font-mono text-xs">
                        {#each preview.uncommitted as path (path)}<li class="truncate">{path}</li>{/each}
                    </ul>
                </div>
            {/if}
        {/if}
        {#if error}<p class="text-destructive">{error}</p>{/if}
    </div>

    {#snippet footer(close)}
        {#if done}
            <Button variant="primary" onclick={close}>Done</Button>
        {:else}
            <Button variant="ghost" onclick={close}>Cancel</Button>
            <Button variant="danger" disabled={preview === null || !isPicked || isFinishing} onclick={finish}>
                {isFinishing ? 'Finishing…' : preview?.uncommitted.length ? 'Discard and finish' : 'Finish'}
            </Button>
        {/if}
    {/snippet}
</Modal>
