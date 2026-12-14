<script lang="ts">
    import { heldKeys } from '@/lib/holdHints';
    import { isMac, shortcutKeys } from '@/lib/shortcuts';

    interface Props {
        /** As written in code: `Mod+O`, `Alt+Enter`. */
        keys: string;
        /** During a hold: the keys without the Hotkey Modifier being held. */
        held?: boolean;
        /** The large caps a window the focus can jump to carries. */
        big?: boolean;
    }

    let { keys, held = false, big = false }: Props = $props();

    let caps = $derived(held ? heldKeys(keys, isMac) : shortcutKeys(keys));
</script>

<span class="inline-flex gap-0.5" aria-label={keys}>
    {#each caps as key, index (index)}
        <kbd
            class="inline-grid place-items-center rounded-[3px] border border-b-[3px] font-mono leading-none font-bold {held
                ? 'border-aqua/60 bg-aqua/15 text-aqua'
                : 'border-border bg-secondary text-muted-foreground'} {big
                ? 'h-8 min-w-8 px-2 text-base'
                : 'h-4.25 min-w-4 px-1 text-[10px]'}"
        >
            {key}
        </kbd>
    {/each}
</span>
