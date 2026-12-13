<script lang="ts">
    import CommandIcon from '@/components/CommandIcon.svelte';
    import Button from '@/components/ui/Button.svelte';
    import { X } from '@lucide/svelte';

    interface Props {
        /** The Window that said it: its title, and its command's icon. */
        from: string;
        icon: string;
        message: string;
        /** Named when the notice came from a Project other than the open one. */
        project?: string;
        /** Focuses the Window; absent when it isn't on the Canvas. */
        onShow?: () => void;
        duration: number;
        /** Given by svelte-sonner. */
        closeToast?: () => void;
    }

    let { from, icon, message, project, onShow, duration, closeToast }: Props = $props();

    function show() {
        onShow?.();
        closeToast?.();
    }
</script>

<!-- DESIGN.md › Parts › Toasts: an agent's notice, variant A in design/agent-notice.html. -->
<div
    class="relative grid w-[360px] grid-cols-[28px_1fr_auto] gap-x-2.5 gap-y-0.5 overflow-hidden rounded-lg border bg-popover py-2.5 pr-2.5 pl-3 text-popover-foreground shadow-[0_18px_50px_-12px_rgb(0_0_0/0.8)]"
>
    <span class="row-span-2 grid size-7 place-items-center rounded-md bg-violet/15 text-violet">
        <CommandIcon {icon} size={15} />
    </span>
    <div class="flex min-w-0 items-baseline gap-1.5 text-xs">
        <span class="truncate font-semibold">{from}</span>
        {#if project}<span class="truncate text-muted-foreground">{project}</span>{/if}
    </div>
    <button
        class="-mt-0.5 grid size-5.5 place-items-center rounded text-muted-foreground hover:bg-accent hover:text-foreground"
        aria-label="Dismiss"
        onclick={() => closeToast?.()}
    >
        <X size={13} />
    </button>
    <p class="col-span-2 col-start-2 text-[12.5px] leading-snug break-words">{message}</p>
    <div class="col-span-2 col-start-2 mt-2 flex gap-1.5">
        {#if onShow}<Button variant="primary" onclick={show}>Show</Button>{/if}
        <Button variant="ghost" onclick={() => closeToast?.()}>Dismiss</Button>
    </div>
    <span
        class="notice-timer absolute inset-x-0 bottom-0 h-0.5 origin-left bg-violet/55"
        style:animation-duration="{duration}ms"
        aria-hidden="true"
    ></span>
</div>
