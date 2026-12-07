import { Link } from '@inertiajs/react';
import { useI18n } from '@/i18n';
import type { Paginated } from '@/types';
import { cn } from '@/lib/utils';

export default function Pagination({ paginator, className }: { paginator: Paginated<unknown>; className?: string }) {
    const { t } = useI18n();

    if (paginator.last_page <= 1) {
        return null;
    }

    return (
        <nav
            aria-label={t('pagination.label')}
            className={cn('flex flex-wrap items-center justify-between gap-3 text-sm', className)}
        >
            <p className="text-slate-500">
                {t('pagination.showing', {
                    from: paginator.from ?? 0,
                    to: paginator.to ?? 0,
                    total: paginator.total,
                })}
            </p>
            <ul className="flex flex-wrap gap-1">
                {paginator.links.map((link, index) => {
                    const label = link.label
                        .replace('&laquo; Previous', `« ${t('pagination.previous')}`)
                        .replace('Next &raquo;', `${t('pagination.next')} »`);
                    const classes = cn(
                        'inline-flex min-w-9 items-center justify-center rounded-md border px-2 py-1.5',
                        link.active
                            ? 'border-slate-900 bg-slate-900 text-white'
                            : 'border-slate-200 bg-white text-slate-700',
                        !link.url && 'cursor-default opacity-50',
                    );

                    return (
                        <li key={`${label}-${index}`}>
                            {link.url ? (
                                <Link
                                    href={link.url}
                                    className={classes}
                                    preserveScroll
                                    aria-current={link.active ? 'page' : undefined}
                                >
                                    {label}
                                </Link>
                            ) : (
                                <span className={classes}>{label}</span>
                            )}
                        </li>
                    );
                })}
            </ul>
        </nav>
    );
}
