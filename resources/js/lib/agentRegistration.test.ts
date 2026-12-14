import { describe, expect, test } from 'bun:test';
import { needsRegistering, registrationLabel } from './agentRegistration';

const registered = { present: true, state: 'registered' } as const;
const missing = { present: true, state: 'missing' } as const;
const absent = { present: false, state: 'missing' } as const;

describe('registrationLabel', () => {
    test('says how each agent stands', () => {
        expect(registrationLabel(registered)).toEqual({ label: 'Registered', tone: 'ok' });
        expect(registrationLabel(missing)).toEqual({ label: 'Not registered', tone: 'warn' });
        expect(registrationLabel({ present: true, state: 'stale' })).toEqual({
            label: 'Runs another copy',
            tone: 'warn',
        });
        expect(registrationLabel(absent)).toEqual({ label: 'Not installed', tone: 'off' });
    });
});

describe('needsRegistering', () => {
    test('only an installed agent without the server needs it', () => {
        expect(needsRegistering({ claude: registered, pi: registered })).toBe(false);
        expect(needsRegistering({ claude: registered, pi: absent })).toBe(false);
        expect(needsRegistering({ claude: missing, pi: registered })).toBe(true);
    });
});
