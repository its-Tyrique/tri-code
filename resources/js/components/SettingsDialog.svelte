<script lang="ts">
    import Modal from '@/components/ui/Modal.svelte';
    import { setGap, setTheme } from '@/lib/settings';
    import { GAP_MAX, THEMES, clampGap } from '@/lib/theme';
    import type { Settings } from '@/types/workspace';

    interface Props {
        settings: Settings;
        onClose: () => void;
    }

    let { settings, onClose }: Props = $props();

    const labelClass =
        'mt-3.5 mb-1.5 text-[11px] font-semibold tracking-[.06em] text-muted-foreground uppercase first:mt-0';
</script>

<!-- The old app's Settings dialog: a page list on the left, the page on the right. Appearance is the only page so far. -->
<Modal title="Settings" width={880} {onClose}>
    <div class="-mx-3.5 -my-3 grid h-[min(640px,calc(100vh-96px))] grid-cols-[216px_1fr]">
        <nav class="border-r border-border p-1.5">
            <button
                class="flex w-full items-center gap-2 rounded-[5px] bg-accent px-2 py-1.5 text-left text-foreground"
                aria-current="page"
            >
                Appearance
            </button>
        </nav>

        <div class="min-h-0 overflow-auto px-5.5 py-4.5">
            <h4 class={labelClass}>Theme</h4>
            <div
                class="inline-flex overflow-hidden rounded-[5px] border border-border"
                role="radiogroup"
                aria-label="Theme"
            >
                {#each THEMES as theme (theme.id)}
                    <button
                        class="px-2.5 py-0.75 text-xs text-muted-foreground not-first:border-l not-first:border-border hover:text-foreground aria-checked:bg-muted aria-checked:text-foreground"
                        role="radio"
                        aria-checked={settings.theme === theme.id}
                        onclick={() => setTheme(theme.id)}
                    >
                        {theme.name}
                    </button>
                {/each}
            </div>
            <p class="mt-1.5 text-[11.5px] leading-snug text-muted-foreground">
                The colours of the whole app, the sidebar and the windows' bars included.
            </p>

            <h4 class={labelClass}>Windows</h4>
            <label class="flex items-center gap-2.5 text-xs text-muted-foreground">
                Gap between windows
                <span class="ml-auto flex items-center gap-1.5">
                    <input
                        class="h-6.5 w-16 rounded border border-input bg-background px-2 text-right text-foreground tabular-nums focus:border-primary focus:outline-none"
                        type="number"
                        min="0"
                        max={GAP_MAX}
                        value={settings.gap}
                        aria-label="Gap between windows"
                        onchange={(event) => setGap(clampGap(event.currentTarget.valueAsNumber, settings.gap))}
                    />
                    px
                </span>
            </label>
            <p class="mt-1.5 text-[11.5px] leading-snug text-muted-foreground">
                The space between the windows on every project's canvas, from 0 to {GAP_MAX}px.
            </p>
        </div>
    </div>
</Modal>
