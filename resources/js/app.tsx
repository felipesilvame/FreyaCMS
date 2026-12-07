import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

void createInertiaApp({
    serverHead: true,
    progress: {
        color: '#2563eb',
    },
});

if (typeof document !== 'undefined') {
    router.on('navigate', (event) => {
        const { locale } = event.detail.page.props;

        if (typeof locale === 'string') {
            document.documentElement.lang = locale;
        }
    });
}

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
