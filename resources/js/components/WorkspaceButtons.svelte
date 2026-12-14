<script lang="ts">
    import HoldFace from '@/components/HoldFace.svelte';
    import { shortcutFor, shortcutLabel, workspaceAction, workspaces } from '@/lib/shortcuts';
    import { goToWorkspace } from '@/lib/windows';
    import type { Project } from '@/types/workspace';

    interface Props {
        project: Project;
        /** How many Windows each workspace has, 0 to 3. */
        workspaceCounts: number[];
    }

    let { project, workspaceCounts }: Props = $props();
</script>

<div class="flex shrink-0 items-center gap-0.5" role="group" aria-label="Workspaces">
    {#each workspaces as workspace (workspace)}
        {@const isActive = workspace === project.workspace}
        {@const hasWindows = (workspaceCounts[workspace] ?? 0) > 0}
        <button
            type="button"
            class={[
                'relative grid h-5.5 w-6.5 place-items-center rounded font-mono text-[11px] tabular-nums transition-colors duration-100',
                isActive
                    ? 'bg-secondary text-foreground'
                    : hasWindows
                      ? 'text-foreground hover:bg-accent'
                      : 'text-muted-foreground hover:bg-accent hover:text-foreground',
            ]}
            title="Workspace {workspace + 1} ({shortcutLabel(
                shortcutFor(workspaceAction('goToWorkspace', workspace)),
            )})"
            aria-label="Workspace {workspace + 1}{hasWindows ? '' : ', empty'}"
            aria-current={isActive}
            onclick={() => !isActive && goToWorkspace(project.id, workspace)}
        >
            <HoldFace keys={shortcutFor(workspaceAction('goToWorkspace', workspace))}>{workspace + 1}</HoldFace>
            {#if hasWindows}
                <span class="absolute bottom-0.5 left-1/2 size-0.75 -translate-x-1/2 rounded-full bg-current"></span>
            {/if}
        </button>
    {/each}
</div>
