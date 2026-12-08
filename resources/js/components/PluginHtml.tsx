import { router } from '@inertiajs/react';
import type { ChangeEvent, FormEvent, MouseEvent } from 'react';

type FormValues = Record<string, FormDataEntryValue | FormDataEntryValue[]>;

/** The path and query of a same-origin address, or null for anything that leaves the site. */
function localPath(address: string | null): string | null {
    if (!address) {
        return null;
    }

    try {
        const url = new URL(address, window.location.href);

        return url.origin === window.location.origin ? `${url.pathname}${url.search}${url.hash}` : null;
    } catch {
        return null;
    }
}

/** A form's fields as plain values. A name ending in `[]`, or used twice, becomes a list. */
function valuesOf(form: HTMLFormElement, submitter: HTMLElement | null): FormValues {
    const values: FormValues = {};

    for (const [rawName, value] of new FormData(form, submitter)) {
        const listed = rawName.endsWith('[]');
        const name = listed ? rawName.slice(0, -2) : rawName;
        const current = values[name];

        if (Array.isArray(current)) {
            current.push(value);
        } else if (current !== undefined) {
            values[name] = [current, value];
        } else {
            values[name] = listed ? [value] : value;
        }
    }

    return values;
}

/**
 * Markup a plugin rendered, already sanitized by the server. Its forms and links go through Inertia, so a
 * visitor adds to a cart or moves between a plugin's pages without the whole site reloading. With `inert`,
 * as in the editor's preview, forms do nothing at all.
 */
export default function PluginHtml({ html, className, inert }: { html: string; className?: string; inert?: boolean }) {
    const onSubmit = (event: FormEvent<HTMLDivElement>) => {
        const form = event.target;
        if (!(form instanceof HTMLFormElement)) {
            return;
        }

        if (inert) {
            event.preventDefault();
            return;
        }

        const action = localPath(form.getAttribute('action') ?? window.location.href);
        if (!action) {
            return;
        }

        event.preventDefault();

        const native = event.nativeEvent;
        const submitter = native instanceof SubmitEvent ? native.submitter : null;
        const confirmation = submitter?.getAttribute('data-confirm') ?? form.getAttribute('data-confirm');

        if (confirmation && !window.confirm(confirmation)) {
            return;
        }

        const data = valuesOf(form, submitter);

        if ((form.getAttribute('method') ?? 'get').toLowerCase() === 'post') {
            router.post(action, data, { preserveScroll: true });
        } else {
            router.get(action.split('?')[0], data, { preserveScroll: true });
        }
    };

    const onChange = (event: ChangeEvent<HTMLDivElement>) => {
        const field: Element = event.target;

        if (
            !inert &&
            field.hasAttribute('data-autosubmit') &&
            (field instanceof HTMLInputElement ||
                field instanceof HTMLSelectElement ||
                field instanceof HTMLTextAreaElement)
        ) {
            field.form?.requestSubmit();
        }
    };

    const onClick = (event: MouseEvent<HTMLDivElement>) => {
        if (inert || event.defaultPrevented || event.button !== 0) {
            return;
        }
        if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) {
            return;
        }

        const link = (event.target as Element).closest('a');
        const href = link?.getAttribute('href');

        if (!link || !href?.startsWith('/') || href.startsWith('//')) {
            return;
        }
        if (link.hasAttribute('target') || link.hasAttribute('download')) {
            return;
        }

        const path = localPath(href);
        const lastSegment = path?.split(/[?#]/)[0].split('/').pop() ?? '';

        // A path with an extension is a file, such as a feed or an export, and loads natively...
        if (!path || lastSegment.includes('.')) {
            return;
        }

        event.preventDefault();
        router.visit(path);
    };

    return (
        <div
            className={className}
            onSubmit={onSubmit}
            onChange={onChange}
            onClick={onClick}
            dangerouslySetInnerHTML={{ __html: html }}
        />
    );
}
