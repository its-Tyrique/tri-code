import type { Command, Window } from '@/types/workspace';

/** What a Window's title bar shows: its name and a lucide icon name. */
export interface WindowTitle {
    name: string;
    icon: string;
}

/**
 * The title for each kind of Window. A terminal takes its Command's; a Command since gone from config
 * still shows its id, with the terminal icon. A label the Window was given wins over the kind's name.
 */
export function windowTitle(window: Window, commands: Command[]): WindowTitle {
    const title = kindTitle(window, commands);
    return { ...title, name: window.label ?? title.name };
}

function kindTitle(window: Window, commands: Command[]): WindowTitle {
    switch (window.kind) {
        case 'git':
            return { name: 'Git', icon: 'GitBranch' };
        case 'editor':
            return { name: 'Editor', icon: 'FileCode' };
        case 'terminal': {
            const command = commands.find((command) => command.id === window.command);
            return command
                ? { name: command.name, icon: command.icon }
                : { name: window.command, icon: 'SquareTerminal' };
        }
    }
}
