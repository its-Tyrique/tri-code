<script lang="ts">
    import { router } from '@inertiajs/svelte';
    import type { Snippet } from 'svelte';

    interface Props {
        /** The name of what goes. */
        title: string;
        url: string;
        onClose: () => void;
        children: Snippet;
    }

    let { title, url, onClose, children }: Props = $props();

    let isRemoving = $state(false);

    function showModal(dialog: HTMLDialogElement) {
        dialog.showModal();
    }

    function remove() {
        isRemoving = true;
        router.delete(url, {
            preserveScroll: true,
            preserveState: true,
            onFinish: () => {
                isRemoving = false;
                onClose();
            },
        });
    }
</script>

<dialog
    use:showModal
    onclose={onClose}
    class="m-auto w-96 rounded-lg border border-border bg-card p-0 text-[13px] text-foreground shadow-2xl backdrop:bg-black/50"
    aria-labelledby="remove-title"
>
    <div class="grid gap-3 p-4">
        <h2 id="remove-title" class="text-sm font-semibold">Remove “{title}”?</h2>
        <p class="text-muted-foreground">{@render children()}</p>

        <form method="dialog" class="mt-1 flex items-center justify-end gap-2">
            <button class="h-7.5 rounded-md px-3 text-muted-foreground hover:bg-accent hover:text-foreground">
                Cancel
            </button>
            <button
                type="button"
                class="h-7.5 rounded-md bg-destructive/15 px-3 text-destructive hover:bg-destructive hover:text-background disabled:opacity-60"
                disabled={isRemoving}
                onclick={remove}
            >
                {isRemoving ? 'Removing…' : 'Remove'}
            </button>
        </form>
    </div>
</dialog>
