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
    class="relative grid size-7 shrink-0 place-items-center overflow-hidden rounded-[7px] text-[13px] font-bold text-background"
    style:background={project.color}
    aria-hidden="true"
>
    {#if failedUrl !== url}
        <!-- Pinned to the tile's edges, as main has it: a 100% size in a centred grid cell lands off centre in WebKit. -->
        <img src={url} alt="" class="absolute inset-0 size-full object-contain" onerror={() => (failedUrl = url)} />
    {:else}
        {project.name.charAt(0).toUpperCase()}
    {/if}
</span>
