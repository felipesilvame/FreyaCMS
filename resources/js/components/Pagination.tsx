import { Link } from '@inertiajs/react';
import type { Paginated } from '@/types';
import { cn } from '@/lib/utils';

export default function Pagination({ paginator, className }: { paginator: Paginated<unknown>; className?: string }) {
    if (paginator.last_page <= 1) {
        return null;
    }

    return (
        <nav
            aria-label="Pagination"
            className={cn('flex flex-wrap items-center justify-between gap-3 text-sm', className)}
        >
            <p className="text-slate-500">
                Showing {paginator.from ?? 0}–{paginator.to ?? 0} of {paginator.total}
            </p>
            <ul className="flex flex-wrap gap-1">
                {paginator.links.map((link, index) => {
                    const label = link.label.replace('&laquo;', '«').replace('&raquo;', '»');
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
