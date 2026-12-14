<script lang="ts">
    import type { Snippet } from 'svelte';
    import Shortcut from '@/components/Shortcut.svelte';
    import { hold } from '@/lib/hold.svelte';

    interface Props {
        /** The control's shortcut, as written in code; none leaves the icon as it is. */
        keys?: string;
        /** False when the key doesn't apply to this control now. */
        when?: boolean;
        children: Snippet;
    }

    let { keys, when = true, children }: Props = $props();
</script>

<!-- A control's icon, which turns into its key while the Hotkey Modifier is held (Hold Hints). The key
     takes the icon's box, so nothing is added to the control or covered. -->
{#if hold.shown && when && keys}
    <Shortcut {keys} held />
{:else}
    {@render children()}
{/if}
