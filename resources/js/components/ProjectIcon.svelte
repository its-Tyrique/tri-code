<script lang="ts">
    import { logoUrl } from '@/lib/logos';
    import type { Project } from '@/types/workspace';

    interface Props {
        project: Project;
    }

    let { project }: Props = $props();

    let url = $derived(logoUrl(project.id, project.logo));
    // The URL that failed to load: the first letter stands in for it until the logo changes.
    let failedUrl = $state<string | null>(null);
</script>

<span
    class="grid size-7 shrink-0 place-items-center overflow-hidden rounded-[7px] text-xs font-bold text-background"
    style:background={project.color}
    aria-hidden="true"
>
    {#if failedUrl !== url}
        <img src={url} alt="" class="size-full object-contain p-1" onerror={() => (failedUrl = url)} />
    {:else}
        {project.name.charAt(0).toUpperCase()}
    {/if}
</span>
