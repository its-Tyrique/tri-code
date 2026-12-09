<script lang="ts">
    import { router } from '@inertiajs/svelte';
    import type { Snippet } from 'svelte';
    import Button from '@/components/ui/Button.svelte';
    import Modal from '@/components/ui/Modal.svelte';

    interface Props {
        /** The name of what goes. */
        title: string;
        url: string;
        onClose: () => void;
        children: Snippet;
    }

    let { title, url, onClose, children }: Props = $props();

    let isRemoving = $state(false);

    function remove(close: () => void) {
        isRemoving = true;
        router.delete(url, {
            preserveScroll: true,
            preserveState: true,
            onFinish: () => {
                isRemoving = false;
                close();
            },
        });
    }
</script>

<Modal title="Remove “{title}”?" width={420} {onClose}>
    <p class="leading-normal text-muted-foreground">{@render children()}</p>

    {#snippet footer(close)}
        <Button variant="ghost" onclick={close}>Cancel</Button>
        <Button variant="danger" disabled={isRemoving} onclick={() => remove(close)}>
            {isRemoving ? 'Removing…' : 'Remove'}
        </Button>
    {/snippet}
</Modal>
