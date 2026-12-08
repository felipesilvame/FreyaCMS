import { Link, usePage } from '@inertiajs/react';
import type { CSSProperties } from 'react';
import { useI18n } from '@/i18n';
import type { MessageKey } from '@/i18n';
import SiteLayout from '@/layouts/SiteLayout';
import type { SharedProps } from '@/types';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

interface Copy {
    title: MessageKey;
    text: MessageKey;
}

const known: Record<number, Copy> = {
    403: { title: 'errors.forbidden', text: 'errors.forbidden_text' },
    404: { title: 'errors.not_found', text: 'errors.not_found_text' },
    419: { title: 'errors.expired', text: 'errors.expired_text' },
    429: { title: 'errors.too_many_requests', text: 'errors.too_many_requests_text' },
    503: { title: 'errors.maintenance', text: 'errors.maintenance_text' },
};

/** Any status without its own copy falls back to its class: 4xx is the visitor's request, 5xx is ours. */
function copyFor(status: number): Copy {
    if (known[status]) {
        return known[status];
    }

    if (status >= 500) {
        return { title: 'errors.server', text: 'errors.server_text' };
    }

    if (status >= 400) {
        return { title: 'errors.client', text: 'errors.client_text' };
    }

    return { title: 'errors.fallback', text: 'errors.client_text' };
}

function Notice({ error }: Props) {
    const { t } = useI18n();
    const copy = copyFor(error.status);
    const isServerError = error.status >= 500;

    // Handlers can raise a 403 with their own sentence (“You can't delete your own account.”); keep it.
    const text = error.status === 403 && error.message !== 'Forbidden' ? error.message : t(copy.text);

    return (
        <section className="mx-auto flex w-full max-w-2xl flex-col items-center px-4 py-20 text-center sm:px-6 sm:py-28">
            <p className="text-7xl font-semibold tracking-tight text-accent sm:text-8xl">{error.status}</p>
            <h1 className="mt-4 text-2xl font-semibold sm:text-3xl">{t(copy.title)}</h1>
            <p className="mt-3 max-w-md text-site-muted">{text}</p>

            <div className="mt-8 flex flex-wrap items-center justify-center gap-3">
                <Link
                    href="/"
                    className="rounded-md bg-accent px-4 py-2 text-sm font-medium text-white hover:opacity-90"
                >
                    {t('errors.back_home')}
                </Link>
                {isServerError && (
                    <button
                        type="button"
                        onClick={() => window.location.reload()}
                        className="rounded-md border border-site-border px-4 py-2 text-sm font-medium hover:bg-site-surface"
                    >
                        {t('errors.try_again')}
                    </button>
                )}
            </div>
        </section>
    );
}

export default function Error({ error }: Props) {
    const { site, menus, auth } = usePage<Partial<SharedProps>>().props;

    // A failure while resolving shared props (the database being down, say) leaves them out; the
    // page then stands alone in the default theme rather than failing a second time.
    if (site && menus && auth) {
        const chrome = error.status >= 500 ? site.error_pages?.server : site.error_pages?.client;

        return (
            <SiteLayout chrome={chrome}>
                <Notice error={error} />
            </SiteLayout>
        );
    }

    return (
        <div
            data-theme="classic"
            style={{ '--accent': '#2563eb' } as CSSProperties}
            className="flex min-h-screen flex-col items-center justify-center bg-site-bg font-sans text-site-fg antialiased"
        >
            <Notice error={error} />
        </div>
    );
}
