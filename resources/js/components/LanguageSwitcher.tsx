import { router } from '@inertiajs/react';
import { locales, useI18n } from '@/i18n';
import { cn } from '@/lib/utils';

/** Saves the chosen language in a cookie on the server, then reloads the current page's props in it. */
export default function LanguageSwitcher({ className }: { className?: string }) {
    const { locale, t } = useI18n();

    const change = (next: string) =>
        router.put('/locale', { locale: next }, { preserveScroll: true, preserveState: true });

    return (
        <select
            aria-label={t('common.language')}
            title={t('common.language')}
            value={locale}
            onChange={(event) => change(event.target.value)}
            className={cn(
                'rounded-md border border-slate-300 bg-white px-2 py-1.5 text-sm text-slate-700 hover:bg-slate-50 focus:border-slate-500 focus:outline-none',
                className,
            )}
        >
            {Object.entries(locales).map(([code, { label }]) => (
                <option key={code} value={code} lang={code}>
                    {label}
                </option>
            ))}
        </select>
    );
}
