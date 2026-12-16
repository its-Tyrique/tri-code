import { describe, expect, test } from 'bun:test';
import type { Command, Window } from '@/types/workspace';
import { windowTitle } from './windowKinds';

const commands: Command[] = [
    { id: 'shell', name: 'Shell', icon: 'SquareTerminal' },
    { id: 'claude', name: 'Claude', icon: 'Asterisk' },
];

const base = {
    id: 1,
    projectId: 1,
    workspace: 0,
    position: 0,
    label: null,
    focusedAt: null,
    minimizedAt: null,
    isMaximized: false,
};

describe('windowTitle', () => {
    test('a terminal Window takes its Command’s name and icon', () => {
        const window: Window = { ...base, kind: 'terminal', command: 'claude' };
        expect(windowTitle(window, commands)).toEqual({ name: 'Claude', icon: 'Asterisk' });
    });

    test('an Editor Window is Editor, with the file icon', () => {
        const window: Window = { ...base, kind: 'editor', command: null, editorState: null };
        expect(windowTitle(window, commands)).toEqual({ name: 'Editor', icon: 'FileCode' });
    });

    test('the Git Window is Git, with the branch icon rather than a Command’s', () => {
        const window: Window = { ...base, kind: 'git', command: null };
        expect(windowTitle(window, commands)).toEqual({ name: 'Git', icon: 'GitBranch' });
    });

    test('a Command gone from config shows its id with the terminal icon', () => {
        const window: Window = { ...base, kind: 'terminal', command: 'aider' };
        expect(windowTitle(window, commands)).toEqual({ name: 'aider', icon: 'SquareTerminal' });
    });

    test('a label wins over the kind’s name, and keeps the icon', () => {
        const window: Window = { ...base, kind: 'git', command: null, label: 'Review' };
        expect(windowTitle(window, commands)).toEqual({ name: 'Review', icon: 'GitBranch' });
    });
});
