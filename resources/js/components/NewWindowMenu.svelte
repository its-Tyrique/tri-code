<script lang="ts">
    import CommandIcon from '@/components/CommandIcon.svelte';
    import Shortcut from '@/components/Shortcut.svelte';
    import HoldFace from '@/components/HoldFace.svelte';
    import { shortcutFor } from '@/lib/shortcuts';
    import { openEditorWindow, openGitWindow, openWindow } from '@/lib/windows';
    import type { Command } from '@/types/workspace';
    import { FileCode, GitBranch, Plus } from '@lucide/svelte';

    interface Props {
        projectId: number;
        commands: Command[];
    }

    let { projectId, commands }: Props = $props();

    let isOpen = $state(false);
    let container: HTMLElement;
    let button: HTMLButtonElement;

    function close({ refocus }: { refocus: boolean }) {
        isOpen = false;
        if (refocus) button.focus();
    }

    function choose(command: Command) {
        close({ refocus: false });
        openWindow(projectId, command.id);
    }

    function items(menu: HTMLElement): HTMLButtonElement[] {
        return [...menu.querySelectorAll<HTMLButtonElement>('[role="menuitem"]')];
    }

    function focusFirstItem(menu: HTMLElement) {
        items(menu)[0]?.focus();
    }

    function onMenuKeydown(event: KeyboardEvent) {
        const menu = event.currentTarget as HTMLElement;
        const all = items(menu);
        const index = all.indexOf(document.activeElement as HTMLButtonElement);
        const moves: Record<string, number> = {
            ArrowDown: (index + 1) % all.length,
            ArrowUp: (index - 1 + all.length) % all.length,
            Home: 0,
            End: all.length - 1,
        };

        if (event.key in moves) {
            all[moves[event.key]]?.focus();
        } else if (event.key === 'Escape') {
            close({ refocus: true });
        } else if (event.key === 'Tab') {
            close({ refocus: false });
            return;
        } else {
            return;
        }
        event.preventDefault();
        event.stopPropagation();
    }

    function onButtonKeydown(event: KeyboardEvent) {
        if (event.key !== 'ArrowDown') return;
        event.preventDefault();
        isOpen = true;
    }

    function onWindowPointerdown(event: PointerEvent) {
        if (isOpen && !container.contains(event.target as Node)) close({ refocus: false });
    }
</script>

<svelte:window onpointerdown={onWindowPointerdown} onblur={() => (isOpen = false)} />

<div class="relative shrink-0" bind:this={container}>
    <button
        type="button"
        class="grid size-5.5 place-items-center rounded text-muted-foreground transition-colors duration-100 hover:bg-accent hover:text-foreground"
        title="New window"
        aria-label="New window"
        aria-haspopup="menu"
        aria-expanded={isOpen}
        bind:this={button}
        onclick={() => (isOpen = !isOpen)}
        onkeydown={onButtonKeydown}
    >
        <HoldFace keys={shortcutFor('newWindow')}><Plus size={14} /></HoldFace>
    </button>
    {#if isOpen}
        <div
            class="menu-fade absolute top-[calc(100%+5px)] right-0 z-50 grid min-w-48 rounded-lg border border-border bg-popover p-1 text-popover-foreground shadow-[0_18px_50px_-12px_var(--shadow)]"
            style:transform-origin="top right"
            role="menu"
            aria-label="New window"
            tabindex="-1"
            {@attach focusFirstItem}
            onkeydown={onMenuKeydown}
        >
            {#each commands as command (command.id)}
                <button
                    type="button"
                    class="flex items-center gap-2 rounded-[5px] px-2 py-1.25 text-left text-[12.5px] text-muted-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground focus:outline-none"
                    role="menuitem"
                    onclick={() => choose(command)}
                >
                    <CommandIcon icon={command.icon} />
                    <span class="grow">{command.name}</span>
                    {#if command.id === 'shell'}
                        <Shortcut keys={shortcutFor('newWindow')} />
                    {/if}
                </button>
            {/each}
            <div class="mx-0.5 my-1 h-px bg-border"></div>
            <button
                type="button"
                class="flex items-center gap-2 rounded-[5px] px-2 py-1.25 text-left text-[12.5px] text-muted-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground focus:outline-none"
                role="menuitem"
                onclick={() => {
                    close({ refocus: false });
                    openGitWindow(projectId);
                }}
            >
                <GitBranch size={14} />
                <span class="grow">Git</span>
            </button>
            <button
                type="button"
                class="flex items-center gap-2 rounded-[5px] px-2 py-1.25 text-left text-[12.5px] text-muted-foreground hover:bg-accent hover:text-foreground focus:bg-accent focus:text-foreground focus:outline-none"
                role="menuitem"
                onclick={() => {
                    close({ refocus: false });
                    openEditorWindow(projectId);
                }}
            >
                <FileCode size={14} />
                <span class="grow">Editor</span>
                <Shortcut keys={shortcutFor('newEditor')} />
            </button>
        </div>
    {/if}
</div>
