import type { Media, PageLayout, ThemeLook } from '@/types';

export function cn(...classes: Array<string | false | null | undefined>): string {
    return classes.filter(Boolean).join(' ');
}

export function mediaUrl(media: Pick<Media, 'path'>): string {
    return `/storage/${media.path}`;
}

export function formatDate(value: string | null | undefined, withTime = false, locale = 'en-US'): string {
    if (!value) {
        return '';
    }

    const date = new Date(value);

    return date.toLocaleString(locale, {
        year: 'numeric',
        month: 'short',
        day: 'numeric',
        ...(withTime ? { hour: 'numeric', minute: '2-digit' } : {}),
    });
}

export function isoDate(value: string | null | undefined): string {
    return value ? new Date(value).toISOString() : '';
}

/** Convert an RFC 3339 timestamp into the value a `datetime-local` input expects. */
export function toLocalInput(value: string | null | undefined): string {
    if (!value) {
        return '';
    }

    const date = new Date(value);
    const pad = (n: number) => String(n).padStart(2, '0');

    return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

/** Convert a `datetime-local` value back into RFC 3339 for the server. */
export function fromLocalInput(value: string): string | null {
    return value ? new Date(value).toISOString() : null;
}

export function formatBytes(bytes: number): string {
    if (bytes < 1024) {
        return `${bytes} B`;
    }

    const units = ['KB', 'MB', 'GB'];
    let size = bytes / 1024;
    let unit = 0;

    while (size >= 1024 && unit < units.length - 1) {
        size /= 1024;
        unit += 1;
    }

    return `${size.toFixed(size >= 10 ? 0 : 1)} ${units[unit]}`;
}

export function slugify(value: string): string {
    return value
        .toLowerCase()
        .normalize('NFD')
        .replace(/[̀-ͯ]/g, '')
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-+|-+$/g, '');
}

export function newId(): string {
    return Math.random().toString(36).slice(2, 10);
}

/** The max-width class for a page's content, following its layout choice and the theme's reading width. */
export function contentWidth(layout: Pick<PageLayout, 'content_width'>, theme: ThemeLook): string {
    switch (layout.content_width) {
        case 'wide':
            return 'max-w-5xl';
        case 'full':
            return 'max-w-none sm:px-10';
        default:
            return theme.layout.reading_width === 'wide' ? 'max-w-3xl' : 'max-w-2xl';
    }
}
