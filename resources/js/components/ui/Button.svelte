<script lang="ts">
    import type { Snippet } from 'svelte';
    import type { HTMLButtonAttributes } from 'svelte/elements';

    interface Props extends HTMLButtonAttributes {
        /** DESIGN.md › Parts › Buttons. */
        variant?: 'ghost' | 'bordered' | 'primary' | 'danger';
        children: Snippet;
    }

    let { variant = 'bordered', type = 'button', children, ...rest }: Props = $props();

    const variants = {
        ghost: 'text-muted-foreground hover:bg-accent hover:text-foreground',
        bordered: 'border border-border text-foreground hover:bg-accent',
        primary: 'bg-primary text-primary-foreground hover:bg-[color-mix(in_oklab,var(--primary)_85%,#000)]',
        danger: 'bg-destructive text-destructive-foreground hover:bg-[color-mix(in_oklab,var(--destructive)_85%,#000)]',
    };
</script>

<button
    {type}
    class="inline-flex h-6.5 items-center justify-center gap-1.5 rounded px-3 text-xs font-medium transition-[background-color,color,scale] duration-100 active:scale-[.97] disabled:pointer-events-none disabled:opacity-50 {variants[
        variant
    ]}"
    {...rest}
>
    {@render children()}
</button>
