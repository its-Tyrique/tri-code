<script module lang="ts">
    import { Asterisk, Pi, SquareTerminal } from '@lucide/svelte';

    // Explicit, so only these icons are bundled rather than all of lucide.
    const icons = { Asterisk, Pi, SquareTerminal };
</script>

<script lang="ts">
    interface Props {
        /** A lucide icon name from a Command; an unknown one shows as a terminal. */
        icon: string;
        size?: number;
        class?: string;
    }

    let { icon, size = 14, class: className = '' }: Props = $props();

    let Icon = $derived(icons[icon as keyof typeof icons] ?? SquareTerminal);
</script>

<Icon {size} class={className} />
