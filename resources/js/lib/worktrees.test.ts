import { describe, expect, test } from 'bun:test';
import {
    finishedMessage,
    fullBranch,
    initialTicks,
    labelOf,
    lookOf,
    sizeLabel,
    tileLabel,
    unprefixed,
    type WorktreeForm,
    worktreesOf,
} from './worktrees';
import type { Project } from '@/types/workspace';

const project = (over: Partial<Project>): Project => ({
    id: 1,
    environmentId: 1,
    name: 'app',
    path: '/code/app',
    position: 0,
    openedAt: null,
    color: '#7aa2f7',
    workspace: 0,
    background: 'none',
    dim: 0,
    transparency: 0,
    frosted: false,
    transparentBars: false,
    logo: null,
    parentId: null,
    branch: null,
    copy: false,
    title: null,
    branchPrefix: null,
    setup: null,
    copyIgnored: null,
    ...over,
});

const repo = project({ branchPrefix: 'waldo/', color: '#ff0000', background: 'aurora' });
const worktree = project({ id: 2, parentId: 1, path: '/code/app.worktrees/fix-sync', branch: 'waldo/fix-sync' });

describe('labelOf', () => {
    test('a title the user gave wins, and is marked as named', () => {
        expect(labelOf({ ...worktree, title: 'Sync fix' }, repo, undefined)).toMatchObject({
            text: 'Sync fix',
            isNamed: true,
        });
    });

    test('else the branch git says it is on, less the prefix', () => {
        const state = { projectId: 2, branch: 'waldo/other', missing: false, isMixed: false };
        expect(labelOf(worktree, repo, state).text).toBe('other');
        expect(labelOf(worktree, repo, undefined).text).toBe('fix-sync');
    });

    test('else the folder name', () => {
        expect(labelOf({ ...worktree, branch: null }, repo, undefined).text).toBe('fix-sync');
    });
});

test('unprefixed leaves a branch that is only the prefix whole', () => {
    expect(unprefixed('waldo/', 'waldo/')).toBe('waldo/');
    expect(unprefixed('main', 'waldo/')).toBe('main');
});

test('a Worktree wears its repo look; a repo its own', () => {
    expect(lookOf(worktree, [repo, worktree])).toBe(repo);
    expect(lookOf(repo, [repo, worktree])).toBe(repo);
    expect(worktreesOf(repo, [repo, worktree])).toEqual([worktree]);
});

test('the rail tile shows the first letters of the last part', () => {
    expect(tileLabel({ text: 'feat/sync', isNamed: false, tip: '' })).toBe('sy');
});

describe('New worktree', () => {
    const form = (copyIgnored: string[]): WorktreeForm => ({
        branchPrefix: null,
        setup: null,
        copyIgnored,
        ignored: [
            { path: '.env', size: 10 },
            { path: 'api/.env.local', size: 10 },
            { path: 'people.csv', size: 10 },
        ],
        branches: [],
        copiedRepos: null,
    });

    test('ticks every env file the first time, then what was ticked last time', () => {
        expect([...initialTicks(form([]))]).toEqual(['.env', 'api/.env.local']);
        expect([...initialTicks(form(['people.csv', 'gone.db']))]).toEqual(['people.csv']);
    });

    test('puts the prefix before the name unless it is typed already', () => {
        expect(fullBranch(' fix-sync ', 'waldo/')).toBe('waldo/fix-sync');
        expect(fullBranch('waldo/fix', 'waldo/')).toBe('waldo/fix');
        expect(fullBranch('fix', '')).toBe('fix');
    });

    test('shows sizes in B, KB and MB', () => {
        expect(sizeLabel(512)).toBe('512 B');
        expect(sizeLabel(4096)).toBe('4 KB');
        expect(sizeLabel(3 * 1024 * 1024)).toBe('3.0 MB');
    });
});

test('Finish says whether the branch was deleted or kept', () => {
    expect(finishedMessage({ branch: 'fix', isBranchDeleted: true })).toBe('Deleted fix: it was merged.');
    expect(finishedMessage({ branch: 'wip', isBranchDeleted: false })).toBe("Kept wip: it isn't merged yet.");
    expect(finishedMessage({ branch: null, isBranchDeleted: false })).toBeNull();
});

test('a Folder Copy whose repos are on different branches is labelled with ≠', () => {
    const copy = project({ id: 2, parentId: 1, path: '/code/suite.worktrees/fix', branch: 'fix', copy: true });
    expect(labelOf(copy, undefined, { projectId: 2, branch: 'fix', missing: false, isMixed: true }).text).toBe('fix ≠');
    expect(labelOf(copy, undefined, { projectId: 2, branch: 'fix', missing: false, isMixed: false }).text).toBe('fix');
});
