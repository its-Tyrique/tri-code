<script lang="ts">
    import { X } from '@lucide/svelte';
    import type { Notice } from '@/lib/pageEvents';

    interface Props {
        notice: Notice;
        /** The Project it came from, when that isn't the open one. */
        projectName?: string;
        /** Whether its Window is on the Canvas, so Show can focus it. */
        canShow: boolean;
        onShow: () => void;
        onDismiss: () => void;
    }

    let { notice, projectName, canShow, onShow, onDismiss }: Props = $props();

    // DESIGN.md › Parts › Toasts: an agent's notice stays 8s, and while the pointer is on it.
    const SHOWN_FOR = 8000;
    let isHovered = $state(false);

    $effect(() => {
        void notice;
        if (isHovered) return;
        const timer = setTimeout(onDismiss, SHOWN_FOR);
        return () => clearTimeout(timer);
    });
</script>

<div
    class="toast-rise absolute bottom-10 left-1/2 z-40 flex max-w-[min(640px,calc(100%-32px))] -translate-x-1/2 items-center gap-3 rounded-md border border-border bg-secondary py-1.5 pr-1.5 pl-3 text-xs"
    role="status"
    onpointerenter={() => (isHovered = true)}
    onpointerleave={() => (isHovered = false)}
>
    <span class="size-[7px] shrink-0 rounded-full bg-violet" aria-hidden="true"></span>
    <p class="min-w-0">
        <span class="font-medium text-foreground">{notice.from}</span>
        {#if projectName}<span class="text-muted-foreground"> in {projectName}</span>{/if}
        <span class="text-muted-foreground"> · </span>
        <span class="text-foreground">{notice.message}</span>
    </p>
    {#if canShow}
        <button
            class="shrink-0 rounded px-1.5 py-0.5 text-primary transition-colors duration-100 hover:bg-accent"
            onclick={onShow}
        >
            Show
        </button>
    {/if}
    <button
        class="grid size-6 shrink-0 place-items-center rounded text-muted-foreground transition-colors duration-100 hover:bg-accent hover:text-foreground"
        aria-label="Dismiss"
        onclick={onDismiss}
    >
        <X size={14} />
    </button>
</div>
