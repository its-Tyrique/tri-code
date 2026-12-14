/** Where an agent stands with the app's MCP server, as `src/services/agent_registration.rs` reads it. */
export interface AgentRegistration {
    /** The agent's command is on the login shell's PATH. */
    present: boolean;
    state: 'missing' | 'registered' | 'stale';
}

/** Claude Code's and pi's registrations, as `GET /agent-registrations` returns them. */
export interface Registrations {
    claude: AgentRegistration;
    pi: AgentRegistration;
}

/** An agent's state in words, and how it reads. */
export function registrationLabel(registration: AgentRegistration): { label: string; tone: 'ok' | 'warn' | 'off' } {
    if (!registration.present) return { label: 'Not installed', tone: 'off' };
    if (registration.state === 'registered') return { label: 'Registered', tone: 'ok' };
    if (registration.state === 'stale') return { label: 'Runs another copy', tone: 'warn' };
    return { label: 'Not registered', tone: 'warn' };
}

/** Whether Register has something to do: an installed agent without this app's server. */
export function needsRegistering(registrations: Registrations): boolean {
    return [registrations.claude, registrations.pi].some(
        (registration) => registration.present && registration.state !== 'registered',
    );
}

/** Reads where Claude Code and pi stand. */
export function fetchRegistrations(): Promise<Registrations> {
    return send('GET');
}

/** Registers the server with every installed agent, and answers where they stand after. */
export function register(): Promise<Registrations> {
    return send('POST');
}

async function send(method: 'GET' | 'POST'): Promise<Registrations> {
    const response = await fetch('/agent-registrations', {
        method,
        headers: { Accept: 'application/json', 'X-XSRF-TOKEN': xsrfToken() },
    });
    if (!response.ok) {
        const body = await response.json().catch(() => null);
        throw new Error(body?.message ?? `The agents could not be read (${response.status}).`);
    }
    return response.json();
}

/** The CSRF token the app puts in the `XSRF-TOKEN` cookie, which `fetch` doesn't send on its own. */
function xsrfToken(): string {
    const cookie = document.cookie.split('; ').find((part) => part.startsWith('XSRF-TOKEN='));
    return cookie ? decodeURIComponent(cookie.slice('XSRF-TOKEN='.length)) : '';
}
