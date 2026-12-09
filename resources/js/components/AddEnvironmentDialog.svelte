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
    class="m-auto w-96 rounded-lg border border-border bg-card p-0 text-[13px] text-foreground shadow-2xl backdrop:bg-black/50"
    aria-labelledby="add-environment-title"
>
    <form class="grid gap-3 p-4" onsubmit={save}>
        <h2 id="add-environment-title" class="text-sm font-semibold">Add environment</h2>

        <label class="grid gap-1">
            <span class="text-xs text-muted-foreground">ssh destination</span>
            <input
                class="h-8 rounded-md border border-border bg-canvas px-2.5 font-mono text-xs outline-none focus:border-primary"
                bind:value={form.destination}
                placeholder="pi@pi.lan, or an alias from ~/.ssh/config"
                autocomplete="off"
                autocapitalize="off"
                spellcheck="false"
                aria-invalid={form.errors.destination ? 'true' : undefined}
                aria-describedby={form.errors.destination ? 'destination-error' : undefined}
            />
            {#if form.errors.destination}
                <span id="destination-error" class="text-xs text-destructive">{form.errors.destination}</span>
            {/if}
        </label>

        <label class="grid gap-1">
            <span class="text-xs text-muted-foreground">
                Name <span class="text-muted-foreground">(optional)</span>
            </span>
            <input
                class="h-8 rounded-md border border-border bg-canvas px-2.5 outline-none focus:border-primary"
                bind:value={form.name}
                placeholder={form.destination || 'Home lab'}
                autocomplete="off"
                aria-invalid={form.errors.name ? 'true' : undefined}
            />
            {#if form.errors.name}
                <span class="text-xs text-destructive">{form.errors.name}</span>
            {/if}
        </label>

        <div class="mt-1 flex items-center justify-end gap-2">
            <button
                type="button"
                class="h-7.5 rounded-md px-3 text-muted-foreground hover:bg-accent hover:text-foreground"
                onclick={() => dialog.close()}
            >
                Cancel
            </button>
            <button
                type="submit"
                class="h-7.5 rounded-md bg-primary/16 px-3 text-primary hover:bg-primary hover:text-background disabled:opacity-60"
                disabled={form.processing}
            >
                {form.processing ? 'Testing connection…' : 'Save'}
            </button>
        </div>
    </form>
</dialog>
