<script lang="ts">
    import { branchSummary, fetchProjectGitStatus, type GitStatus } from '@/lib/git';
    import { GitBranch } from '@lucide/svelte';

    interface Props {
        /** The open Project, whose branch the line shows; none when no Project is open. */
        projectId: number | null;
        /** tri-code's version, shown at the right. */
        version: string;
    }

    let { projectId, version }: Props = $props();

    // What the line shows of the open Project's git: its status, or why there is none.
    let status = $state<GitStatus | null>(null);
    let problem = $state<string | null>(null);

    async function refresh(id: number) {
        try {
            status = await fetchProjectGitStatus(id);
            problem = null;
        } catch (failure) {
            status = null;
            problem = failure instanceof Error ? failure.message : 'git could not be read';
        }
    }

    // Read again when the Project changes, and when the app comes back to the front, since git may have moved.
    $effect(() => {
        if (projectId !== null) void refresh(projectId);
        else {
            status = null;
            problem = null;
        }
    });
</script>

<svelte:window onfocus={() => projectId !== null && refresh(projectId)} />

<footer
    class="flex h-6.5 shrink-0 items-center gap-3.5 border-t border-border bg-sidebar px-2.5 font-mono text-[11px] whitespace-nowrap text-muted-foreground"
>
    {#if status}
        {@const summary = branchSummary(status)}
        <span class="flex min-w-0 items-center gap-1.5" title="The open Project's branch">
            <GitBranch size={12} />
            <span
                class="truncate"
                class:text-destructive={summary.tone === 'bad'}
                class:text-warning={summary.tone === 'warn'}
                class:text-foreground={summary.tone === 'ok'}
            >
                {summary.branch}
            </span>
            <span>{summary.detail}</span>
        </span>
    {:else if problem}
        <span class="min-w-0 truncate text-destructive" title={problem}>{problem}</span>
    {/if}

    <span class="ml-auto shrink-0">v{version}</span>
</footer>
