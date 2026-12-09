<script lang="ts">
    import { useForm } from '@inertiajs/svelte';

    interface Props {
        isOpen: boolean;
    }

    let { isOpen = $bindable() }: Props = $props();

    let dialog: HTMLDialogElement;
    const form = useForm({ destination: '', name: '' });

    $effect(() => {
        if (isOpen && !dialog.open) dialog.showModal();
        if (!isOpen && dialog.open) dialog.close();
    });

    function save(event: SubmitEvent) {
        event.preventDefault();
        form.post('/environments', {
            preserveScroll: true,
            preserveState: true,
            onSuccess: () => {
                form.reset();
                isOpen = false;
            },
        });
    }

    function closed() {
        isOpen = false;
        form.clearErrors();
    }
</script>

<dialog
    bind:this={dialog}
    onclose={closed}
    class="m-auto w-96 rounded-lg border border-edge bg-panel p-0 text-[13px] text-ink shadow-2xl backdrop:bg-black/50"
    aria-labelledby="add-environment-title"
>
    <form class="grid gap-3 p-4" onsubmit={save}>
        <h2 id="add-environment-title" class="text-sm font-semibold">Add environment</h2>

        <label class="grid gap-1">
            <span class="text-xs text-muted">ssh destination</span>
            <input
                class="h-8 rounded-md border border-edge bg-canvas px-2.5 font-mono text-xs outline-none focus:border-accent"
                bind:value={form.destination}
                placeholder="pi@pi.lan, or an alias from ~/.ssh/config"
                autocomplete="off"
                autocapitalize="off"
                spellcheck="false"
                aria-invalid={form.errors.destination ? 'true' : undefined}
                aria-describedby={form.errors.destination ? 'destination-error' : undefined}
            />
            {#if form.errors.destination}
                <span id="destination-error" class="text-xs text-bad">{form.errors.destination}</span>
            {/if}
        </label>

        <label class="grid gap-1">
            <span class="text-xs text-muted">Name <span class="text-faint">(optional)</span></span>
            <input
                class="h-8 rounded-md border border-edge bg-canvas px-2.5 outline-none focus:border-accent"
                bind:value={form.name}
                placeholder={form.destination || 'Home lab'}
                autocomplete="off"
                aria-invalid={form.errors.name ? 'true' : undefined}
            />
            {#if form.errors.name}
                <span class="text-xs text-bad">{form.errors.name}</span>
            {/if}
        </label>

        <div class="mt-1 flex items-center justify-end gap-2">
            <button
                type="button"
                class="h-7.5 rounded-md px-3 text-muted hover:bg-raised hover:text-ink"
                onclick={() => dialog.close()}
            >
                Cancel
            </button>
            <button
                type="submit"
                class="h-7.5 rounded-md bg-accent-bg px-3 text-accent hover:bg-accent hover:text-canvas disabled:opacity-60"
                disabled={form.processing}
            >
                {form.processing ? 'Testing connection…' : 'Save'}
            </button>
        </div>
    </form>
</dialog>
