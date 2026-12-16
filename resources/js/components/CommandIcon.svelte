<script module lang="ts">
    import { Asterisk, FileCode, GitBranch, Pi, SquareTerminal } from '@lucide/svelte';

    // Explicit, so only these icons are bundled rather than all of lucide.
    const icons = { Asterisk, FileCode, GitBranch, Pi, SquareTerminal };
</script>

<script lang="ts">
    interface Props {
        /** A lucide icon name, from a Command or a Window's kind; an unknown one shows as a terminal. */
        icon: string;
        size?: number;
        class?: string;
    }

    let { icon, size = 14, class: className = '' }: Props = $props();

    let Icon = $derived(icons[icon as keyof typeof icons] ?? SquareTerminal);
</script>

<Icon {size} class={className} />
