<script lang="ts">
    import { shortcutKeys } from '@/lib/shortcuts';

    interface Props {
        /** As written in code: `Mod+O`, `Alt+Enter`. */
        keys: string;
    }

    let { keys }: Props = $props();
</script>

<span class="inline-flex gap-0.5" aria-label={keys}>
    {#each shortcutKeys(keys) as key, index (index)}
        <kbd
            class="inline-grid h-4.25 min-w-4 place-items-center rounded-[3px] border border-b-[3px] border-border bg-secondary px-1 font-mono text-[10px] leading-none font-bold text-muted-foreground"
        >
            {key}
        </kbd>
    {/each}
</span>
