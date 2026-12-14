<script module lang="ts">
    // Recent picks outlive the box, not the page: as in main, they aren't saved.
    let recent: string[] = [];
</script>

<script lang="ts">
    import { onMount, tick } from 'svelte';
    import Shortcut from '@/components/Shortcut.svelte';
    import { remember, search, type PaletteCommand } from '@/lib/palette';

    interface Props {
        /** Everything it can run now, built fresh each time it opens. */
        commands: PaletteCommand[];
        onClose: () => void;
    }

    let { commands, onClose }: Props = $props();

    let dialog: HTMLDialogElement;
    let input: HTMLInputElement;
    let list: HTMLDivElement | undefined = $state();
    let query = $state('');
    let highlighted = $state(0);

    let sections = $derived(search(commands, query, recent));
    let rows = $derived(sections.flatMap((section) => section.rows));

    onMount(() => {
        dialog.showModal();
        input.focus();
    });

    function run(command: PaletteCommand) {
        recent = remember(recent, command.id);
        dialog.close();
        command.run();
    }

    async function move(by: number) {
        if (rows.length === 0) return;
        highlighted = (highlighted + by + rows.length) % rows.length;
        await tick();
        list?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' });
    }

    function onKeydown(event: KeyboardEvent) {
        if (event.key === 'ArrowDown') move(1);
        else if (event.key === 'ArrowUp') move(-1);
        else if (event.key === 'Enter' && rows[highlighted]) run(rows[highlighted].command);
        else return;
        event.preventDefault();
    }

    /** The title in pieces, the matched letters marked. */
    function pieces(title: string, indexes: number[] = []): { text: string; isHit: boolean }[] {
        return [...title].map((text, index) => ({ text, isHit: indexes.includes(index) }));
    }
</script>

<!-- A clear scrim: a press outside the box closes it, and Escape does (the dialog's own). -->
<dialog
    bind:this={dialog}
    class="m-0 h-full max-h-none w-full max-w-none bg-transparent p-0 text-[13px] text-foreground backdrop:bg-transparent"
    aria-label="Command palette"
    onclose={onClose}
    onpointerdown={(event) => event.target === dialog && dialog.close()}
>
    <div
        class="modal-rise mx-auto mt-[12vh] flex max-h-[60vh] w-[min(560px,100%-32px)] flex-col overflow-hidden rounded-[10px] border border-border bg-popover shadow-[0_30px_80px_-20px_var(--shadow)]"
    >
        <input
            bind:this={input}
            bind:value={query}
            oninput={() => (highlighted = 0)}
            onkeydown={onKeydown}
            class="h-10 shrink-0 border-b border-border bg-transparent px-3.5 outline-none placeholder:text-muted-foreground"
            placeholder="Run a command…"
            role="combobox"
            aria-expanded="true"
            aria-controls="palette-list"
            aria-activedescendant={rows[highlighted] ? `palette-${rows[highlighted].command.id}` : undefined}
            spellcheck="false"
        />
        <div bind:this={list} id="palette-list" class="grow overflow-auto p-1" role="listbox">
            {#each sections as section, sectionIndex (section.head + sectionIndex)}
                {#if section.head}
                    <div
                        class="px-2.5 pt-2 pb-1 text-[10.5px] font-semibold tracking-[.06em] text-muted-foreground uppercase"
                    >
                        {section.head}
                    </div>
                {/if}
                {#each section.rows as row (row.command.id)}
                    {@const index = rows.indexOf(row)}
                    <div
                        id="palette-{row.command.id}"
                        class="flex cursor-default items-center gap-2 rounded-md px-2.5 py-1.5 aria-selected:bg-accent"
                        role="option"
                        tabindex="-1"
                        aria-selected={index === highlighted}
                        onpointermove={() => (highlighted = index)}
                        onclick={() => run(row.command)}
                        onkeydown={() => {}}
                    >
                        <span class="shrink-0">
                            {#each pieces(row.command.title, row.match?.indexes) as piece, pieceIndex (pieceIndex)}<span
                                    class:text-primary={piece.isHit}
                                    class:font-semibold={piece.isHit}
                                >
                                    {piece.text}
                                </span>{/each}
                        </span>
                        {#if row.command.hint}
                            <span class="min-w-0 truncate text-xs text-muted-foreground">{row.command.hint}</span>
                        {/if}
                        {#if row.command.shortcut}
                            <span class="ml-auto shrink-0 pl-3"><Shortcut keys={row.command.shortcut} /></span>
                        {/if}
                    </div>
                {/each}
            {:else}
                <p class="px-2.5 py-3 text-muted-foreground">No command matches “{query}”.</p>
            {/each}
        </div>
    </div>
</dialog>
