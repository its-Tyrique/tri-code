<script lang="ts">
    import { X } from '@lucide/svelte';
    import { onMount, type Snippet } from 'svelte';

    interface Props {
        title: string;
        /** The box's width in px; it never gets wider than the window less 32px. */
        width?: number;
        onClose: () => void;
        /** Beside the title, before the close button. */
        header?: Snippet;
        children: Snippet;
        /** Right-aligned actions; `close` closes the dialog as Escape does. */
        footer?: Snippet<[close: () => void]>;
    }

    let { title, width = 440, onClose, header, children, footer }: Props = $props();

    let dialog: HTMLDialogElement;
    const titleId = `modal-${Math.random().toString(36).slice(2)}`;

    onMount(() => dialog.showModal());

    const close = () => dialog.close();

    // The dialog element fills the window and is the scrim, so a press on it is a press outside the box.
    function onPointerDown(event: PointerEvent) {
        if (event.target === dialog) close();
    }
</script>

<dialog
    bind:this={dialog}
    class="m-0 grid h-full max-h-none w-full max-w-none place-items-center bg-scrim p-0 text-[13px] text-foreground backdrop:bg-transparent"
    aria-labelledby={titleId}
    onclose={onClose}
    onpointerdown={onPointerDown}
>
    <div
        class="modal-rise flex max-h-[calc(100%-32px)] flex-col overflow-hidden rounded-[10px] border border-border bg-popover shadow-[0_30px_80px_-20px_var(--shadow)]"
        style:width="min({width}px, 100% - 32px)"
    >
        <header class="flex shrink-0 items-center gap-2 border-b border-border py-2.5 pr-2.5 pl-3.5">
            <h2 id={titleId} class="font-semibold">{title}</h2>
            <div class="ml-auto flex items-center gap-2">
                {@render header?.()}
                <button
                    class="grid size-6 place-items-center rounded text-muted-foreground hover:bg-accent hover:text-foreground"
                    aria-label="Close"
                    onclick={close}
                >
                    <X size={14} />
                </button>
            </div>
        </header>

        <div class="min-h-0 overflow-auto px-3.5 py-3">
            {@render children()}
        </div>

        {#if footer}
            <footer class="flex shrink-0 items-center justify-end gap-2 border-t border-border px-3.5 py-2.5">
                {@render footer(close)}
            </footer>
        {/if}
    </div>
</dialog>
