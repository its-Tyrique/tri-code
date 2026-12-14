import { describe, expect, test } from 'bun:test';
import {
    branchSummary,
    type Change,
    changeLabel,
    type DiffLine,
    diffSide,
    type GitStatus,
    isChecking,
    nextStep,
    type PullRequest,
    sideLetter,
    splitPath,
    splitRows,
} from './git';

function change(code: string, path = 'a.rs'): Change {
    return { code, path, staged: code[0] !== ' ' && code[0] !== '?', unstaged: code[1] !== ' ', conflicted: false };
}

describe('changeLabel', () => {
    test('an untracked file is untracked', () => {
        expect(changeLabel('??')).toBe('Untracked');
    });

    test('a working-tree edit is modified, and an index addition is added', () => {
        expect(changeLabel(' M')).toBe('Modified');
        expect(changeLabel('A ')).toBe('Added');
    });

    test('a deletion wins over the other letter', () => {
        expect(changeLabel(' D')).toBe('Deleted');
        expect(changeLabel('MD')).toBe('Deleted');
    });

    test('a rename is a rename', () => {
        expect(changeLabel('R ')).toBe('Renamed');
    });
});

describe('branchSummary', () => {
    test('a clean branch reads ok', () => {
        expect(branchSummary({ branch: 'main', changes: [] })).toEqual({ branch: 'main', detail: 'clean', tone: 'ok' });
    });

    test('changed files read as a count, in warning', () => {
        const summary = branchSummary({
            branch: 'main',
            changes: [change(' M'), change('??', 'b')],
        });
        expect(summary).toEqual({ branch: 'main', detail: '2 changed', tone: 'warn' });
    });

    test('a detached HEAD is bad, whatever changed', () => {
        expect(branchSummary({ branch: 'HEAD (detached)', changes: [] }).tone).toBe('bad');
    });
});

describe('sideLetter', () => {
    test('each list shows its own side of the change', () => {
        expect(sideLetter(change('MD'), 'staged')).toEqual({ letter: 'M', tone: 'text-warning' });
        expect(sideLetter(change('MD'), 'unstaged')).toEqual({ letter: 'D', tone: 'text-destructive' });
    });

    test('an untracked file reads U, as a new one', () => {
        expect(sideLetter(change('??'), 'unstaged')).toEqual({ letter: 'U', tone: 'text-success' });
    });

    test('a rename is violet', () => {
        expect(sideLetter(change('R '), 'staged').tone).toBe('text-violet');
    });
});

describe('splitPath', () => {
    test('the folder keeps its slash, so the two read back as the path', () => {
        expect(splitPath('src/services/git.rs')).toEqual({ folder: 'src/services/', name: 'git.rs' });
    });

    test('a file at the top has no folder', () => {
        expect(splitPath('readme.md')).toEqual({ folder: '', name: 'readme.md' });
    });
});

describe('diffSide', () => {
    test('an untracked file in Changes is all new; the Staged list diffs the index', () => {
        expect(diffSide(change('??'), 'unstaged')).toBe('untracked');
        expect(diffSide(change(' M'), 'unstaged')).toBe('unstaged');
        expect(diffSide(change('MM'), 'staged')).toBe('staged');
    });
});

describe('splitRows', () => {
    const line = (kind: DiffLine['kind'], text: string): DiffLine => ({ kind, old: null, new: null, text });

    test('context sits on both sides, and removed lines face the added ones after them', () => {
        const keep = line('context', 'keep');
        const old = line('removed', 'old');
        const one = line('added', 'one');
        const two = line('added', 'two');

        expect(splitRows([keep, old, one, two, keep])).toEqual([
            { left: keep, right: keep },
            { left: old, right: one },
            { left: null, right: two },
            { left: keep, right: keep },
        ]);
    });

    test('a removal with nothing added leaves the right side empty', () => {
        const gone = line('removed', 'gone');
        expect(splitRows([gone])).toEqual([{ left: gone, right: null }]);
    });
});

describe('nextStep', () => {
    const status = (over: Partial<GitStatus>): GitStatus => ({
        branch: 'main',
        upstream: 'origin/main',
        ahead: 0,
        behind: 0,
        changes: [],
        operation: null,
        ...over,
    });

    test('commits to pull come before commits to push', () => {
        expect(nextStep(status({ ahead: 1, behind: 2 }))).toBe('pull');
        expect(nextStep(status({ ahead: 1 }))).toBe('push');
    });

    test('a branch never pushed lights Push', () => {
        expect(nextStep(status({ upstream: null }))).toBe('push');
    });

    test('nothing is lit when in step, or while a pull is stopped', () => {
        expect(nextStep(status({}))).toBe(null);
        expect(nextStep(status({ behind: 1, operation: 'rebase' }))).toBe(null);
    });

    const pullRequest = (over: Partial<PullRequest>): PullRequest => ({
        number: 52,
        title: 'Stage',
        state: 'open',
        url: 'https://github.com/a/b/pull/52',
        isDraft: false,
        base: 'main',
        mergeable: 'mergeable',
        checks: [],
        ...over,
    });

    test('a pushed feature branch with no open pull request lights PR', () => {
        const feature = status({ branch: 'feature', upstream: 'origin/feature' });
        expect(nextStep(feature, null)).toBe('pr');
        expect(nextStep(feature, pullRequest({ state: 'merged' }))).toBe('pr');
        expect(nextStep(feature, pullRequest({ checks: [{ name: 't', outcome: 'pending' }] }))).toBe(null);
        expect(nextStep(feature)).toBe(null);
        expect(nextStep(status({}), null)).toBe(null);
    });

    test('an open pull request ready to merge lights Merge', () => {
        const feature = status({ branch: 'feature', upstream: 'origin/feature' });
        expect(nextStep(feature, pullRequest({ checks: [{ name: 't', outcome: 'passed' }] }))).toBe('merge');
        expect(nextStep(feature, pullRequest({ isDraft: true }))).toBe(null);
        expect(nextStep(feature, pullRequest({ mergeable: 'conflicting' }))).toBe(null);
        expect(nextStep(feature, pullRequest({ checks: [{ name: 't', outcome: 'failed' }] }))).toBe(null);
    });
});

describe('isChecking', () => {
    test('an open pull request with a running check is read again', () => {
        const running = { name: 'test', outcome: 'pending' } as const;
        const open: PullRequest = {
            number: 1,
            title: 't',
            state: 'open',
            url: '',
            isDraft: false,
            base: 'main',
            mergeable: 'unknown',
            checks: [running],
        };
        expect(isChecking(open)).toBe(true);
        expect(isChecking({ ...open, checks: [{ name: 'test', outcome: 'passed' }] })).toBe(false);
        expect(isChecking({ ...open, state: 'merged' })).toBe(false);
        expect(isChecking(null)).toBe(false);
    });
});
