import type { Media, Paginated } from '@/types';

export class RequestError extends Error {
    constructor(
        public status: number,
        public errors: Record<string, string>,
        message: string,
    ) {
        super(message);
    }
}

function csrfToken(): string {
    const match = document.cookie.split('; ').find((cookie) => cookie.startsWith('XSRF-TOKEN='));

    return match ? decodeURIComponent(match.slice('XSRF-TOKEN='.length)) : '';
}

async function send<T>(method: string, url: string, body?: BodyInit, headers: Record<string, string> = {}): Promise<T> {
    const response = await fetch(url, {
        method,
        body,
        credentials: 'same-origin',
        headers: {
            Accept: 'application/json',
            'X-Requested-With': 'XMLHttpRequest',
            'X-XSRF-TOKEN': csrfToken(),
            ...headers,
        },
    });

    if (response.ok) {
        return (await response.json()) as T;
    }

    let errors: Record<string, string> = {};
    let message = response.statusText || 'Request failed';

    try {
        const payload = (await response.json()) as { message?: string; errors?: Record<string, string | string[]> };
        message = payload.message ?? message;
        errors = Object.fromEntries(
            Object.entries(payload.errors ?? {}).map(([key, value]) => [key, Array.isArray(value) ? value[0] : value]),
        );
    } catch {
        // Non-JSON error bodies keep the status text.
    }

    throw new RequestError(response.status, errors, message);
}

export function getJson<T>(url: string): Promise<T> {
    return send<T>('GET', url);
}

export function postJson<T>(url: string, data: unknown): Promise<T> {
    return send<T>('POST', url, JSON.stringify(data), { 'Content-Type': 'application/json' });
}

export function uploadMedia(file: File, extra: Record<string, string> = {}): Promise<Media> {
    const body = new FormData();
    body.append('file', file);

    for (const [key, value] of Object.entries(extra)) {
        body.append(key, value);
    }

    return send<Media>('POST', '/admin/media', body);
}

export function fetchMedia(params: { kind?: string; q?: string; page?: number }): Promise<Paginated<Media>> {
    const query = new URLSearchParams();

    if (params.kind) query.set('kind', params.kind);
    if (params.q) query.set('q', params.q);
    if (params.page && params.page > 1) query.set('page', String(params.page));

    const suffix = query.toString();

    return getJson<Paginated<Media>>(`/admin/media${suffix ? `?${suffix}` : ''}`);
}
