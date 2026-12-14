<script lang="ts">
    import Button from '@/components/ui/Button.svelte';
    import { fetchRemotes, type Remote } from '@/lib/git';
    import { X } from '@lucide/svelte';

    interface Props {
        windowId: number;
        branch: string;
        isBusy: boolean;
        /** Pushes to the remote picked, which becomes the branch's upstream. */
        onPush: (remote: string) => void;
        onClose: () => void;
    }

    let { windowId, branch, isBusy, onPush, onClose }: Props = $props();

    let remotes = $state<Remote[] | null>(null);
    let unpushed = $state(0);
    let picked = $state<string | null>(null);
    let error = $state<string | null>(null);

    $effect(() => {
        fetchRemotes(windowId)
            .then((answer) => {
                remotes = answer.remotes;
                unpushed = answer.unpushed;
                picked = answer.remotes[0]?.name ?? null;
            })
            .catch((failure: unknown) => {
                error = failure instanceof Error ? failure.message : 'The remotes could not be read.';
            });
    });

    function onKeydown(event: KeyboardEvent) {
        if (event.key === 'Escape') onClose();
    }
</script>

<svelte:window onkeydown={onKeydown} />

<div
    class="absolute inset-y-0 right-0 z-10 flex w-95 max-w-full flex-col border-l border-border bg-popover shadow-[-18px_0_50px_-12px_var(--shadow)]"
    role="dialog"
    aria-label="Push {branch}"
>
    <div class="flex h-8 shrink-0 items-center border-b border-border pr-2 pl-3 font-semibold">
        <span class="min-w-0 truncate">Push <span class="font-mono text-[11px]">{branch}</span></span>
        <button
            type="button"
            class="ml-auto grid size-5.5 place-items-center rounded text-muted-foreground hover:bg-accent hover:text-foreground"
            aria-label="Close"
            onclick={onClose}
        >
            <X size={14} />
        </button>
    </div>

    <div class="grid gap-2.5 p-3">
        <span class="text-[11px] font-semibold tracking-[.06em] text-muted-foreground uppercase">To remote</span>
        {#if error}
            <p class="text-destructive">{error}</p>
        {:else if remotes && remotes.length === 0}
            <p class="text-muted-foreground">This repository has no remotes. Add one with git remote add.</p>
        {:else if remotes}
            <div class="grid gap-0.5" role="radiogroup" aria-label="Remote">
                {#each remotes as remote (remote.name)}
                    <button
                        type="button"
                        role="radio"
                        aria-checked={picked === remote.name}
                        class="flex items-center gap-2 rounded-[5px] px-2 py-1.25 text-left {picked === remote.name
                            ? 'bg-secondary'
                            : 'hover:bg-accent'}"
                        onclick={() => (picked = remote.name)}
                    >
                        <span
                            class="size-2.5 shrink-0 rounded-full border {picked === remote.name
                                ? 'border-[3px] border-primary'
                                : 'border-muted-foreground'}"
                        ></span>
                        <span class="font-mono text-[11px] text-foreground">{remote.name}</span>
                        <span class="min-w-0 truncate text-muted-foreground">{remote.url}</span>
                    </button>
                {/each}
            </div>
            <span class="text-muted-foreground">It becomes this branch's upstream: later pushes and pulls use it.</span>
        {/if}
    </div>

    <div class="mt-auto flex justify-end gap-2 border-t border-border px-3 py-2.5">
        <Button variant="ghost" onclick={onClose}>Cancel</Button>
        <Button variant="primary" disabled={!picked || isBusy} onclick={() => picked && onPush(picked)}>
            {isBusy ? 'Pushing…' : unpushed === 1 ? 'Push 1 commit' : `Push ${unpushed} commits`}
        </Button>
    </div>
</div>
