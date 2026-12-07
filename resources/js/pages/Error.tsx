import { Link } from '@inertiajs/react';
import { useI18n } from '@/i18n';
import type { MessageKey } from '@/i18n';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

const titles: Record<number, MessageKey> = {
    403: 'errors.forbidden',
    404: 'errors.not_found',
    419: 'errors.expired',
    429: 'errors.too_many_requests',
    500: 'errors.server',
    503: 'errors.maintenance',
};

export default function Error({ error }: Props) {
    const { t } = useI18n();

    return (
        <div className="flex min-h-screen items-center justify-center bg-white px-6 text-[#1b1b18]">
            <main className="max-w-md text-center">
                <p className="text-sm font-medium text-[#706f6c]">{error.status}</p>
                <h1 className="mt-2 text-3xl font-semibold">{t(titles[error.status] ?? 'errors.fallback')}</h1>
                <p className="mt-3 text-[#706f6c]">{error.message}</p>
                <Link
                    href="/"
                    className="mt-6 inline-block rounded-md bg-[#1b1b18] px-4 py-2 text-sm font-medium text-white"
                >
                    {t('errors.back_home')}
                </Link>
            </main>
        </div>
    );
}
