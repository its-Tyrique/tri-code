<script lang="ts">
    interface Props {
        error: {
            status: number;
            message: string;
        };
    }

    let { error }: Props = $props();
</script>

<div class="flex h-full items-center justify-center px-6">
    <main class="flex items-center gap-4 text-muted-foreground">
        <span class="border-r border-border pr-4 text-lg font-medium text-foreground">{error.status}</span>
        <p class="text-sm">{error.message}</p>
    </main>
</div>
