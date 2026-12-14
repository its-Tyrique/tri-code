<script lang="ts">
    import AgentSettings from '@/components/AgentSettings.svelte';
    import Modal from '@/components/ui/Modal.svelte';
    import { usePage } from '@inertiajs/svelte';
    import { setCodeFont, setGap, setInterfaceFont, setTheme } from '@/lib/settings';
    import { clampGap } from '@/lib/theme';
    import type { Appearance, Settings } from '@/types/workspace';

    interface Props {
        settings: Settings;
        onClose: () => void;
    }

    let { settings, onClose }: Props = $props();

    const page = usePage<{ appearance: Appearance }>();
    // A font the server refused: the visit's validation errors, which the page carries until the next visit.
    const errors = $derived((page.props.errors ?? {}) as Record<string, string>);
    let appearance = $derived(page.props.appearance);
    let section = $state<'appearance' | 'agents'>('appearance');
    const sections = [
        { id: 'appearance', name: 'Appearance' },
        { id: 'agents', name: 'Agents' },
    ] as const;

    const labelClass =
        'mt-3.5 mb-1.5 text-[11px] font-semibold tracking-[.06em] text-muted-foreground uppercase first:mt-0';
</script>

<!-- The old app's Settings dialog: a page list on the left, the page on the right. -->
<Modal title="Settings" width={880} {onClose}>
    <div class="-mx-3.5 -my-3 grid h-[min(640px,calc(100vh-96px))] grid-cols-[216px_1fr]">
        <nav class="border-r border-border p-1.5">
            {#each sections as page (page.id)}
                <button
                    class="flex w-full items-center gap-2 rounded-[5px] px-2 py-1.5 text-left text-muted-foreground hover:text-foreground aria-[current=page]:bg-accent aria-[current=page]:text-foreground"
                    aria-current={section === page.id ? 'page' : undefined}
                    onclick={() => (section = page.id)}
                >
                    {page.name}
                </button>
            {/each}
        </nav>

        <div class="min-h-0 overflow-auto px-5.5 py-4.5">
            {#if section === 'agents'}
                <AgentSettings {labelClass} />
            {:else}
                <h4 class={labelClass}>Theme</h4>
                <div
                    class="inline-flex overflow-hidden rounded-[5px] border border-border"
                    role="radiogroup"
                    aria-label="Theme"
                >
                    {#each appearance.themes as theme (theme.id)}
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
                            max={appearance.gapMax}
                            value={settings.gap}
                            aria-label="Gap between windows"
                            onchange={(event) =>
                                setGap(clampGap(event.currentTarget.valueAsNumber, settings.gap, appearance.gapMax))}
                        />
                        px
                    </span>
                </label>
                <p class="mt-1.5 text-[11.5px] leading-snug text-muted-foreground">
                    The space between the windows on every project's canvas, from 0 to {appearance.gapMax}px.
                </p>

                <h4 class={labelClass}>Fonts</h4>
                <div class="grid gap-2">
                    <label class="flex items-center gap-2.5 text-xs text-muted-foreground">
                        Interface font
                        <input
                            class="ml-auto h-6.5 w-48 rounded border border-input bg-background px-2 text-foreground focus:border-primary focus:outline-none"
                            type="text"
                            placeholder="Default"
                            value={settings.interfaceFont ?? ''}
                            aria-label="Interface font"
                            onchange={(event) => setInterfaceFont(event.currentTarget.value.trim() || null)}
                        />
                    </label>
                    {#if errors.interfaceFont}
                        <p class="text-xs text-destructive">{errors.interfaceFont}</p>
                    {/if}
                    <label class="flex items-center gap-2.5 text-xs text-muted-foreground">
                        Code font
                        <input
                            class="ml-auto h-6.5 w-48 rounded border border-input bg-background px-2 text-foreground focus:border-primary focus:outline-none"
                            type="text"
                            placeholder="Default"
                            value={settings.codeFont ?? ''}
                            aria-label="Code font"
                            onchange={(event) => setCodeFont(event.currentTarget.value.trim() || null)}
                        />
                    </label>
                    {#if errors.codeFont}
                        <p class="text-xs text-destructive">{errors.codeFont}</p>
                    {/if}
                </div>
                <p class="mt-1.5 text-[11.5px] leading-snug text-muted-foreground">
                    A font that isn't installed stays named here, and the default shows until it is. Empty goes back to
                    the default.
                </p>
            {/if}
        </div>
    </div>
</Modal>
