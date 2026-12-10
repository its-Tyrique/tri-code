<script lang="ts">
    import { changeLabel, fetchGitStatus, type GitStatus } from '@/lib/git';
    import { RefreshCw } from '@lucide/svelte';

    interface Props {
        windowId: number;
    }

    let { windowId }: Props = $props();

    let status = $state<GitStatus | null>(null);
    let error = $state<string | null>(null);
    let isLoading = $state(false);

    // Reads the status again: when the Window opens, and on Refresh.
    async function refresh() {
        isLoading = true;
        try {
            status = await fetchGitStatus(windowId);
            error = null;
        } catch (failure) {
            error = failure instanceof Error ? failure.message : 'The changes could not be read.';
        } finally {
            isLoading = false;
        }
    }

    $effect(() => {
        void refresh();
    });
</script>

<div class="flex h-full flex-col text-xs">
    <div class="flex h-7 shrink-0 items-center gap-2 border-b border-border px-2.5">
        {#if status}
            <span class="font-mono text-[11px] text-foreground">{status.branch}</span>
            <span class="text-muted-foreground">{status.changes.length} changed</span>
        {/if}
        <button
            class="ml-auto grid size-5.5 place-items-center rounded text-muted-foreground hover:bg-accent hover:text-foreground"
            aria-label="Refresh"
            title="Refresh"
            disabled={isLoading}
            onclick={refresh}
        >
            <RefreshCw size={14} />
        </button>
    </div>

    <div class="min-h-0 grow overflow-auto p-1.5">
        {#if error}
            <p class="px-1 text-destructive">{error}</p>
        {:else if status && status.changes.length === 0}
            <p class="px-1 text-muted-foreground">Nothing has changed.</p>
        {:else if status}
            <ul class="grid gap-px">
                {#each status.changes as change (change.code + change.path)}
                    <li class="flex items-center gap-2 rounded-[5px] px-2 py-1 hover:bg-accent">
                        <span class="w-16 shrink-0 text-muted-foreground">{changeLabel(change.code)}</span>
                        <span class="min-w-0 truncate font-mono text-[11px] text-foreground">{change.path}</span>
                    </li>
                {/each}
            </ul>
        {/if}
    </div>
</div>
