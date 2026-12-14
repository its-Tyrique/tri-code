<script lang="ts">
    import {
        type Change,
        type DiffLayout,
        type DiffLine,
        diffSide,
        fetchDiff,
        type FileDiff,
        type GitStatus,
        savedDiffLayout,
        saveDiffLayout,
        splitPath,
        splitRows,
    } from '@/lib/git';

    interface Props {
        windowId: number;
        change: Change;
        /** The list the file was picked from: its staged side, or the working tree. */
        list: 'staged' | 'unstaged';
        /** The read the change came from: each new one reads the diff again. */
        status: GitStatus;
    }

    let { windowId, change, list, status }: Props = $props();

    let diff = $state<FileDiff | null>(null);
    let error = $state<string | null>(null);
    let layout = $state<DiffLayout>(savedDiffLayout());

    const side = $derived(diffSide(change, list));
    const path = $derived(splitPath(change.path));
    const sideLabel = $derived(side === 'staged' ? '● staged' : side === 'untracked' ? '○ untracked' : '○ not staged');

    let reads = 0;

    $effect(() => {
        void status;
        const read = ++reads;
        fetchDiff(windowId, change, side)
            .then((next) => {
                if (read !== reads) return;
                diff = next;
                error = null;
            })
            .catch((failure: unknown) => {
                if (read !== reads) return;
                error = failure instanceof Error ? failure.message : 'The diff could not be read.';
            });
    });

    function choose(next: DiffLayout) {
        layout = next;
        saveDiffLayout(next);
    }

    const tint = { context: '', added: 'bg-success/10', removed: 'bg-destructive/10' };
    const sign = { context: ' ', added: '+', removed: '−' };
    const signTone = { context: '', added: 'text-success', removed: 'text-destructive' };
</script>

{#snippet number(value: number | null)}
    <span class="pr-2 text-right text-muted-foreground/70 select-none">{value ?? ''}</span>
{/snippet}

{#snippet half(line: DiffLine | null, isAfter: boolean)}
    <div
        class="grid grid-cols-[40px_1fr] {line ? tint[line.kind] : 'bg-accent/40'} {isAfter
            ? 'border-l border-border'
            : ''}"
    >
        {@render number(line ? (isAfter ? line.new : line.old) : null)}
        <span class="min-w-0 overflow-hidden whitespace-pre">{line?.text ?? ''}</span>
    </div>
{/snippet}

<div class="flex min-h-0 min-w-0 flex-col">
    <div class="flex h-8 shrink-0 items-center gap-2 border-b border-border pr-2 pl-3">
        <span class="min-w-0 truncate font-mono text-[11px]" title={change.path}>
            <span class="text-muted-foreground">{path.folder}</span><b class="font-semibold">{path.name}</b>
        </span>
        {#if diff && !diff.binary}
            <span class="shrink-0 font-mono text-[11px] tabular-nums">
                <span class="text-success">+{diff.added}</span>
                <span class="text-destructive">−{diff.removed}</span>
            </span>
        {/if}
        <span class="grow"></span>
        <span class="shrink-0 text-[11px] text-muted-foreground">{sideLabel}</span>
        <div class="flex shrink-0 overflow-hidden rounded border border-border" role="group" aria-label="Diff layout">
            {#each [['unified', 'Unified'], ['split', 'Split']] as const as [value, label] (value)}
                <button
                    type="button"
                    class="px-2 py-0.5 text-[11.5px] {layout === value
                        ? 'bg-secondary text-foreground'
                        : 'text-muted-foreground hover:text-foreground'}"
                    aria-pressed={layout === value}
                    onclick={() => choose(value)}
                >
                    {label}
                </button>
            {/each}
        </div>
    </div>

    <div class="min-h-0 grow overflow-auto font-mono text-[11px] leading-[18px]">
        {#if error}
            <p class="p-3 font-sans text-xs text-destructive">{error}</p>
        {:else if diff?.binary}
            <p class="p-3 font-sans text-xs text-muted-foreground">Binary file: no diff to show.</p>
        {:else if diff && diff.hunks.length === 0}
            <p class="p-3 font-sans text-xs text-muted-foreground">No lines changed.</p>
        {:else if diff}
            <div class={layout === 'unified' ? 'w-max min-w-full' : ''}>
                {#each diff.hunks as hunk, index (index)}
                    <div class="border-y border-border bg-card px-3 whitespace-pre text-muted-foreground">
                        {hunk.header}
                    </div>
                    {#if layout === 'unified'}
                        {#each hunk.lines as line, at (at)}
                            <div class="grid grid-cols-[40px_40px_14px_1fr] whitespace-pre {tint[line.kind]}">
                                {@render number(line.old)}
                                {@render number(line.new)}
                                <span class={signTone[line.kind]}>{sign[line.kind]}</span>
                                <span class="pr-3">{line.text}</span>
                            </div>
                        {/each}
                    {:else}
                        {#each splitRows(hunk.lines) as row, at (at)}
                            <div class="grid grid-cols-2">
                                {@render half(row.left, false)}
                                {@render half(row.right, true)}
                            </div>
                        {/each}
                    {/if}
                {/each}
                {#if diff.cutOffAt}
                    <p class="p-3 font-sans text-xs text-muted-foreground">
                        Showing the first 5,000 lines of {diff.cutOffAt.toLocaleString()}. The rest of this diff is cut
                        off.
                    </p>
                {/if}
            </div>
        {/if}
    </div>
</div>
