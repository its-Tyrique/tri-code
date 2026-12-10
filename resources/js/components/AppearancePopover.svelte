<script lang="ts">
    import {
        setBackdrop,
        setDim,
        setFrosted,
        setProjectColour,
        setTransparency,
        setTransparentBars,
    } from '@/lib/appearance';
    import { backdropCss } from '@/lib/backdrop';
    import type { Appearance, Project } from '@/types/workspace';
    import { usePage } from '@inertiajs/svelte';

    interface Props {
        project: Project;
        /** Where the popover opens, at the corner of the menu it came from. */
        x: number;
        y: number;
        onClose: () => void;
    }

    let { project, x, y, onClose }: Props = $props();

    // A shared prop: the options and limits come from the server, which holds the Project to them.
    const page = usePage<{ appearance: Appearance }>();
    let appearance = $derived(page.props.appearance);

    let element: HTMLElement | undefined = $state();

    // The Dim while its slider is dragged, before the server has the value; then the Project's own.
    let draggedDim = $state<number | null>(null);
    let shownDim = $derived(draggedDim ?? project.dim);
    let draggedTransparency = $state<number | null>(null);
    let shownTransparency = $derived(draggedTransparency ?? project.transparency);

    // A press outside closes it, as the old app's popover did; a press inside is left alone.
    function onPointerDown(event: PointerEvent) {
        if (element && event.target instanceof Node && !element.contains(event.target)) onClose();
    }

    function onKeyDown(event: KeyboardEvent) {
        if (event.key === 'Escape') onClose();
    }
</script>

<svelte:window onpointerdown={onPointerDown} onkeydown={onKeyDown} />

<div
    bind:this={element}
    class="menu-fade fixed z-50 grid w-64 gap-3 rounded-lg border border-border bg-popover p-3 text-popover-foreground shadow-[0_18px_50px_-12px_var(--shadow)]"
    style:left="{x}px"
    style:top="{y}px"
    role="dialog"
    aria-label="Appearance of {project.name}"
>
    <div class="flex items-baseline justify-between gap-2">
        <span class="truncate font-semibold">{project.name}</span>
        <span class="text-[11px] text-muted-foreground">appearance</span>
    </div>

    <section class="grid gap-1.5">
        <h4 class="text-[11px] font-semibold tracking-[.06em] text-muted-foreground uppercase">Accent</h4>
        <div class="flex flex-wrap items-center gap-1.5">
            {#each appearance.projectColors as color (color)}
                <button
                    type="button"
                    class="size-5 rounded-full border border-border focus-visible:outline-1 focus-visible:outline-ring aria-pressed:outline-1 aria-pressed:outline-offset-2 aria-pressed:outline-foreground"
                    style:background={color}
                    aria-label="Accent {color}"
                    aria-pressed={project.color === color}
                    onclick={() => setProjectColour(project.id, color)}
                ></button>
            {/each}
            <label
                class="grid size-5 cursor-pointer place-items-center rounded-full border border-border text-[13px] text-muted-foreground"
                title="Custom colour"
            >
                +
                <input
                    class="sr-only"
                    type="color"
                    value={project.color}
                    aria-label="Custom accent colour"
                    onchange={(event) => setProjectColour(project.id, event.currentTarget.value)}
                />
            </label>
        </div>
    </section>

    <section class="grid gap-1.5">
        <h4 class="text-[11px] font-semibold tracking-[.06em] text-muted-foreground uppercase">Background</h4>
        <div class="grid grid-cols-5 gap-1.5">
            {#each appearance.backdrops as backdrop (backdrop.id)}
                <button
                    type="button"
                    class="grid gap-1 text-center text-[11px] text-muted-foreground hover:text-foreground aria-pressed:text-foreground"
                    aria-pressed={project.background === backdrop.id}
                    onclick={() => setBackdrop(project.id, backdrop.id)}
                >
                    <span
                        class="block h-9 rounded-md border border-border"
                        class:outline={project.background === backdrop.id}
                        class:outline-offset-2={project.background === backdrop.id}
                        class:outline-primary={project.background === backdrop.id}
                        style:background={backdropCss(backdrop.id, project.color)}
                    ></span>
                    {backdrop.name}
                </button>
            {/each}
        </div>
    </section>

    <section class="grid gap-1.5">
        <div
            class="flex items-center justify-between text-[11px] font-semibold tracking-[.06em] text-muted-foreground uppercase"
        >
            <label for="dim">Dim</label>
            <span class="font-normal tracking-normal text-foreground tabular-nums">{shownDim}%</span>
        </div>
        <input
            id="dim"
            class="w-full accent-primary"
            type="range"
            min="0"
            max={appearance.percentMax}
            step="5"
            value={shownDim}
            oninput={(event) => (draggedDim = Number(event.currentTarget.value))}
            onchange={(event) => {
                setDim(project.id, Number(event.currentTarget.value));
                draggedDim = null;
            }}
        />
    </section>

    <section class="grid gap-1.5">
        <div
            class="flex items-center justify-between text-[11px] font-semibold tracking-[.06em] text-muted-foreground uppercase"
        >
            <label for="transparency">Transparency</label>
            <span class="font-normal tracking-normal text-foreground tabular-nums">{shownTransparency}%</span>
        </div>
        <input
            id="transparency"
            class="w-full accent-primary"
            type="range"
            min="0"
            max={appearance.percentMax}
            step="5"
            value={shownTransparency}
            oninput={(event) => (draggedTransparency = Number(event.currentTarget.value))}
            onchange={(event) => {
                setTransparency(project.id, Number(event.currentTarget.value));
                draggedTransparency = null;
            }}
        />
        <button
            type="button"
            role="switch"
            class="flex h-6 items-center justify-between text-[12px] text-foreground"
            aria-checked={project.frosted}
            onclick={() => setFrosted(project.id, !project.frosted)}
        >
            Frosted (blur)
            <span
                class="relative h-4 w-7 rounded-full transition-colors"
                class:bg-primary={project.frosted}
                class:bg-secondary={!project.frosted}
            >
                <span
                    class="absolute top-0.5 size-3 rounded-full transition-[left]"
                    class:left-3.5={project.frosted}
                    class:left-0.5={!project.frosted}
                    class:bg-primary-foreground={project.frosted}
                    class:bg-muted-foreground={!project.frosted}
                ></span>
            </span>
        </button>
        <button
            type="button"
            role="switch"
            class="flex h-6 items-center justify-between text-[12px] text-foreground"
            aria-checked={project.transparentBars}
            onclick={() => setTransparentBars(project.id, !project.transparentBars)}
        >
            Sidebar and bars too
            <span
                class="relative h-4 w-7 rounded-full transition-colors"
                class:bg-primary={project.transparentBars}
                class:bg-secondary={!project.transparentBars}
            >
                <span
                    class="absolute top-0.5 size-3 rounded-full transition-[left]"
                    class:left-3.5={project.transparentBars}
                    class:left-0.5={!project.transparentBars}
                    class:bg-primary-foreground={project.transparentBars}
                    class:bg-muted-foreground={!project.transparentBars}
                ></span>
            </span>
        </button>
    </section>
</div>
