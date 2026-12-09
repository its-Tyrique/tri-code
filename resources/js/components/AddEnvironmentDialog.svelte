<script lang="ts">
    import { useForm } from '@inertiajs/svelte';
    import Button from '@/components/ui/Button.svelte';
    import Modal from '@/components/ui/Modal.svelte';
    import { inputClass } from '@/lib/ui';

    interface Props {
        onClose: () => void;
    }

    let { onClose }: Props = $props();

    const form = useForm({ destination: '', name: '' });

    function save(event: SubmitEvent) {
        event.preventDefault();
        form.post('/environments', { preserveScroll: true, preserveState: true, onSuccess: onClose });
    }

    function focus(input: HTMLInputElement) {
        input.focus();
    }
</script>

<Modal title="Add environment" width={440} {onClose}>
    <form id="add-environment" class="grid gap-3" onsubmit={save}>
        <label class="grid gap-1">
            <span class="text-xs font-medium">ssh destination</span>
            <input
                class="{inputClass} font-mono text-xs"
                bind:value={form.destination}
                placeholder="pi@pi.lan, or an alias from ~/.ssh/config"
                autocomplete="off"
                autocapitalize="off"
                spellcheck="false"
                aria-invalid={form.errors.destination ? 'true' : undefined}
                aria-describedby={form.errors.destination ? 'destination-error' : undefined}
                use:focus
            />
            {#if form.errors.destination}
                <span id="destination-error" class="text-xs text-destructive">{form.errors.destination}</span>
            {/if}
        </label>

        <label class="grid gap-1">
            <span class="text-xs font-medium">
                Name <span class="font-normal text-muted-foreground">optional</span>
            </span>
            <input
                class={inputClass}
                bind:value={form.name}
                placeholder={form.destination || 'Home lab'}
                autocomplete="off"
                aria-invalid={form.errors.name ? 'true' : undefined}
            />
            {#if form.errors.name}
                <span class="text-xs text-destructive">{form.errors.name}</span>
            {/if}
        </label>

        <p class="text-[11.5px] leading-[1.45] text-muted-foreground">
            The connection is tested when you save. A host that can't be reached is still added, and can be retried.
        </p>
    </form>

    {#snippet footer(close)}
        <Button variant="ghost" onclick={close}>Cancel</Button>
        <Button variant="primary" type="submit" form="add-environment" disabled={form.processing}>
            {form.processing ? 'Testing connection…' : 'Add'}
        </Button>
    {/snippet}
</Modal>
