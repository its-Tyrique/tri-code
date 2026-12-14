/** The CSRF token the app puts in the `XSRF-TOKEN` cookie, which `fetch` doesn't send on its own. */
export function xsrfToken(): string {
    const cookie = document.cookie.split('; ').find((part) => part.startsWith('XSRF-TOKEN='));
    return cookie ? decodeURIComponent(cookie.slice('XSRF-TOKEN='.length)) : '';
}

/**
 * Sends JSON and reads the JSON answer. A failed request rejects with the message the server gave,
 * or `fallback` and the status when it gave none.
 */
export async function sendJson<T>(method: string, url: string, body: unknown, fallback: string): Promise<T> {
    const response = await fetch(url, {
        method,
        headers: { Accept: 'application/json', 'Content-Type': 'application/json', 'X-XSRF-TOKEN': xsrfToken() },
        body: JSON.stringify(body),
    });
    if (!response.ok) {
        const answer = await response.json().catch(() => null);
        throw new Error(answer?.message ?? `${fallback} (${response.status}).`);
    }
    return response.json();
}

/** Reads JSON. A failed read rejects with the message the server gave, or `fallback` and the status. */
export async function getJson<T>(url: string, fallback: string): Promise<T> {
    const response = await fetch(url, { headers: { Accept: 'application/json' } });
    if (!response.ok) {
        const answer = await response.json().catch(() => null);
        throw new Error(answer?.message ?? `${fallback} (${response.status}).`);
    }
    return response.json();
}
