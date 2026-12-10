/** The logos a Project's folder offers: the Auto icon's file, and every logo the folder has, likely ones first. */
export interface LogoList {
    auto: string | null;
    logos: string[];
}

/** The Project's logo as the sidebar draws it: its chosen file, or the Auto icon when none is chosen. */
export function logoUrl(projectId: number, logo: string | null): string {
    // The query changes with the choice, so the browser never shows the old logo.
    return `/projects/${projectId}/logo?v=${encodeURIComponent(logo ?? 'auto')}`;
}

/** A candidate's preview in the picker, whether or not it is the Project's choice. */
export function previewUrl(projectId: number, file: string): string {
    return `/projects/${projectId}/logo?file=${encodeURIComponent(file)}`;
}

/** Lists the logos the Project's folder offers. A failed read rejects with the server's message. */
export async function fetchLogos(projectId: number): Promise<LogoList> {
    const response = await fetch(`/projects/${projectId}/logos`, { headers: { Accept: 'application/json' } });
    if (!response.ok) {
        const body = await response.json().catch(() => null);
        throw new Error(body?.message ?? 'The logos could not be listed.');
    }
    return response.json();
}
