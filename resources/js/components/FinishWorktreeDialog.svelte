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
            const finished = await finishWorktree(worktree.id, preview.uncommitted.length > 0);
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
            <Button variant="danger" disabled={preview === null || isFinishing} onclick={finish}>
                {isFinishing ? 'Finishing…' : preview?.uncommitted.length ? 'Discard and finish' : 'Finish'}
            </Button>
        {/if}
    {/snippet}
</Modal>
