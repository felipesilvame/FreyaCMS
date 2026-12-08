import { Link, router, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';
import { Fragment, useState } from 'react';
import Toast from '@/components/Toast';
import { useI18n } from '@/i18n';
import type { MessageKey } from '@/i18n';
import { cn } from '@/lib/utils';
import type { Permissions, SharedProps } from '@/types';

interface NavItem {
    label: MessageKey;
    href: string;
    show?: keyof Permissions;
    match?: string;
    external?: boolean;
}

const navigation: NavItem[] = [
    { label: 'admin.nav.dashboard', href: '/admin', match: '/admin' },
    { label: 'admin.nav.posts', href: '/admin/posts', show: 'posts' },
    { label: 'admin.nav.pages', href: '/admin/pages', show: 'pages' },
    { label: 'admin.nav.media', href: '/admin/media', show: 'media' },
    { label: 'admin.nav.categories', href: '/admin/categories', show: 'posts' },
    { label: 'admin.nav.tags', href: '/admin/tags', show: 'posts' },
    { label: 'admin.nav.comments', href: '/admin/comments', show: 'comments' },
    { label: 'admin.nav.menus', href: '/admin/menus', show: 'appearance' },
    { label: 'admin.nav.theme', href: '/admin/theme', show: 'appearance' },
    { label: 'admin.nav.settings', href: '/admin/settings', show: 'settings' },
    { label: 'admin.nav.users', href: '/admin/users', show: 'users' },
    { label: 'admin.nav.plugins', href: '/admin/plugins', show: 'plugins' },
    { label: 'admin.nav.profile', href: '/admin/profile' },
    { label: 'admin.nav.website', href: '/', external: true },
];

export default function AdminLayout({ children }: { children: ReactNode }) {
    const page = usePage<SharedProps>();
    const { t } = useI18n();
    const { auth, site } = page.props;
    const currentUrl = page.url;
    const [open, setOpen] = useState(false);

    const items = navigation.filter((item) => !item.show || auth.can[item.show]);

    const isActive = (item: NavItem) => {
        if (item.external) {
            return false;
        }

        const path = currentUrl.split('?')[0];

        return item.match ? path === item.match : path.startsWith(item.href);
    };

    const logout = () => router.post('/logout');

    const nav = (
        <nav aria-label={t('admin.nav_label')} className="flex flex-col gap-0.5">
            {items.map((item) => {
                const className = cn(
                    'rounded-md px-3 py-2 text-sm font-medium transition',
                    isActive(item)
                        ? 'bg-slate-900 text-white'
                        : 'text-slate-600 hover:bg-slate-100 hover:text-slate-900',
                );

                return item.external ? (
                    <Fragment key={item.href}>
                        <hr className="my-2 border-slate-200" />
                        <a href={item.href} className={className}>
                            ← {t(item.label)}
                        </a>
                    </Fragment>
                ) : (
                    <Link key={item.href} href={item.href} onClick={() => setOpen(false)} className={className}>
                        {t(item.label)}
                    </Link>
                );
            })}
        </nav>
    );

    return (
        <div className="min-h-screen bg-slate-50 text-slate-900">
            <header className="sticky top-0 z-30 border-b border-slate-200 bg-white">
                <div className="flex items-center justify-between gap-4 px-4 py-3 lg:px-6">
                    <div className="flex items-center gap-3">
                        <button
                            type="button"
                            className="rounded-md p-2 text-slate-600 hover:bg-slate-100 lg:hidden"
                            onClick={() => setOpen((value) => !value)}
                            aria-expanded={open}
                            aria-controls="admin-nav"
                            aria-label={t('admin.toggle_navigation')}
                        >
                            <span className="block h-0.5 w-5 bg-current" />
                            <span className="mt-1 block h-0.5 w-5 bg-current" />
                            <span className="mt-1 block h-0.5 w-5 bg-current" />
                        </button>
                        <Link href="/admin" className="text-base font-semibold">
                            {site.site_title}
                        </Link>
                    </div>
                    <div className="flex items-center gap-3 text-sm">
                        {auth.user && (
                            <Link
                                href="/admin/profile"
                                className="hidden text-slate-600 hover:text-slate-900 sm:inline"
                            >
                                {auth.user.name}{' '}
                                <span className="text-slate-400">· {t(`roles.${auth.user.role}`)}</span>
                            </Link>
                        )}
                        <button
                            type="button"
                            onClick={logout}
                            className="rounded-md border border-slate-300 px-3 py-1.5 hover:bg-slate-50"
                        >
                            {t('admin.log_out')}
                        </button>
                    </div>
                </div>
                {open && (
                    <div id="admin-nav" className="border-t border-slate-200 p-3 lg:hidden">
                        {nav}
                    </div>
                )}
            </header>

            <div className="mx-auto flex w-full max-w-7xl gap-8 px-4 py-6 lg:px-6">
                <aside className="hidden w-52 shrink-0 lg:block">{nav}</aside>
                <main className="min-w-0 flex-1">{children}</main>
            </div>

            <Toast />
        </div>
    );
}
