import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';
import { useEffect, useState } from 'react';
import Toast from '@/components/Toast';
import { useI18n } from '@/i18n';
import { cn } from '@/lib/utils';
import type { MenuNode, PageChrome, PluginPageChrome, SharedProps } from '@/types';

export const siteFonts: Record<string, string> = {
    sans: 'font-sans',
    serif: 'font-serif',
    mono: 'font-mono',
};

function isExternal(url: string): boolean {
    return /^https?:\/\//i.test(url);
}

function MenuLink({ node, className, onClick }: { node: MenuNode; className?: string; onClick?: () => void }) {
    if (isExternal(node.url) || node.opens_in_new_tab) {
        return (
            <a
                href={node.url}
                className={className}
                target={node.opens_in_new_tab ? '_blank' : undefined}
                rel={node.opens_in_new_tab ? 'noopener noreferrer' : undefined}
            >
                {node.label}
            </a>
        );
    }

    return (
        <Link href={node.url} className={className} onClick={onClick}>
            {node.label}
        </Link>
    );
}

function DesktopMenu({ nodes }: { nodes: MenuNode[] }) {
    return (
        <ul className="flex items-center gap-1">
            {nodes.map((node) => (
                <li key={node.id} className="group relative">
                    <MenuLink node={node} className="rounded-md px-3 py-2 text-sm font-medium hover:bg-site-surface" />
                    {node.children.length > 0 && (
                        <ul className="invisible absolute top-full left-0 z-20 min-w-48 rounded-md border border-site-border bg-site-bg p-1 opacity-0 shadow-lg transition group-hover:visible group-hover:opacity-100 group-focus-within:visible group-focus-within:opacity-100">
                            {node.children.map((child) => (
                                <li key={child.id}>
                                    <MenuLink
                                        node={child}
                                        className="block rounded px-3 py-2 text-sm hover:bg-site-surface"
                                    />
                                </li>
                            ))}
                        </ul>
                    )}
                </li>
            ))}
        </ul>
    );
}

function MobileMenu({ nodes, onNavigate }: { nodes: MenuNode[]; onNavigate: () => void }) {
    return (
        <ul className="flex flex-col gap-1">
            {nodes.map((node) => (
                <li key={node.id}>
                    <MenuLink
                        node={node}
                        onClick={onNavigate}
                        className="block rounded-md px-3 py-2 text-base font-medium hover:bg-site-surface"
                    />
                    {node.children.length > 0 && (
                        <ul className="ml-4 flex flex-col gap-1 border-l border-site-border pl-2">
                            {node.children.map((child) => (
                                <li key={child.id}>
                                    <MenuLink
                                        node={child}
                                        onClick={onNavigate}
                                        className="block rounded-md px-3 py-1.5 text-sm hover:bg-site-surface"
                                    />
                                </li>
                            ))}
                        </ul>
                    )}
                </li>
            ))}
        </ul>
    );
}

/** The frame comes from `chrome` when given, otherwise from the page being shown: a post, or a plugin's page. */
export default function SiteLayout({ children, chrome }: { children: ReactNode; chrome?: PageChrome }) {
    const {
        site,
        menus: siteMenus,
        auth,
        post,
        plugins,
        chrome: pluginChrome,
    } = usePage<SharedProps & { post?: Partial<PageChrome>; chrome?: Partial<PluginPageChrome> }>().props;
    const { t } = useI18n();
    const [open, setOpen] = useState(false);
    const scripts = (plugins?.scripts ?? []).join('\n');

    // Scripts of plugins the administrator allowed to run in visitors' browsers, each loaded once.
    useEffect(() => {
        for (const src of scripts.split('\n').filter(Boolean)) {
            const loaded = Array.from(document.scripts).some((script) => script.getAttribute('src') === src);

            if (!loaded) {
                const script = document.createElement('script');
                script.src = src;
                script.defer = true;
                document.head.appendChild(script);
            }
        }
    }, [scripts]);

    const frame = chrome ?? pluginChrome ?? post;
    const menus = { ...siteMenus, ...pluginChrome?.menus };
    const showHeader = frame?.show_header ?? true;
    const showNavigation = frame?.show_navigation ?? true;
    const showFooter = frame?.show_footer ?? true;

    const primary = menus.primary ?? [];
    const mobile = menus.mobile ?? primary;
    const footer = menus.footer ?? [];

    return (
        <div
            data-theme={site.theme}
            style={{ '--accent': site.accent_color } as React.CSSProperties}
            className={cn(
                'flex min-h-screen flex-col bg-site-bg text-site-fg antialiased',
                siteFonts[site.font] ?? 'font-sans',
            )}
        >
            <a
                href="#main"
                className="sr-only focus:not-sr-only focus:absolute focus:top-2 focus:left-2 focus:z-50 focus:rounded focus:bg-accent focus:px-3 focus:py-2 focus:text-white"
            >
                {t('site.skip_to_content')}
            </a>

            {(showHeader || showNavigation) && (
                <header className="border-b border-site-border">
                    <div
                        className={cn(
                            'mx-auto flex w-full max-w-6xl items-center gap-6 px-4 sm:px-6',
                            showHeader ? 'justify-between py-4' : 'justify-center py-2',
                        )}
                    >
                        {showHeader && (
                            <div>
                                <Link href="/" className="text-xl font-semibold tracking-tight">
                                    {site.site_title}
                                </Link>
                                {site.tagline && <p className="text-xs text-site-muted">{site.tagline}</p>}
                            </div>
                        )}

                        {showNavigation && (
                            <div className="hidden md:block">
                                <DesktopMenu nodes={primary} />
                            </div>
                        )}

                        <div className="flex items-center gap-2">
                            {showHeader &&
                                (auth.user ? (
                                    <Link
                                        href="/admin"
                                        className="hidden rounded-md border border-site-border px-3 py-1.5 text-sm hover:bg-site-surface md:inline-flex"
                                    >
                                        {t('common.dashboard')}
                                    </Link>
                                ) : (
                                    <Link
                                        href="/login"
                                        className="hidden text-sm text-site-muted hover:text-site-fg md:inline"
                                    >
                                        {t('common.log_in')}
                                    </Link>
                                ))}
                            {showNavigation && (
                                <button
                                    type="button"
                                    className="rounded-md border border-site-border p-2 md:hidden"
                                    onClick={() => setOpen((value) => !value)}
                                    aria-expanded={open}
                                    aria-controls="mobile-menu"
                                    aria-label={t('site.toggle_menu')}
                                >
                                    <span className="block h-0.5 w-5 bg-current" />
                                    <span className="mt-1 block h-0.5 w-5 bg-current" />
                                    <span className="mt-1 block h-0.5 w-5 bg-current" />
                                </button>
                            )}
                        </div>
                    </div>

                    {showNavigation && open && (
                        <nav
                            id="mobile-menu"
                            aria-label={t('site.mobile_menu')}
                            className="border-t border-site-border px-4 py-3 md:hidden"
                        >
                            <MobileMenu nodes={mobile} onNavigate={() => setOpen(false)} />
                            <div className="mt-3 border-t border-site-border pt-3">
                                {auth.user ? (
                                    <Link
                                        href="/admin"
                                        className="block px-3 py-2 text-sm"
                                        onClick={() => setOpen(false)}
                                    >
                                        {t('common.dashboard')}
                                    </Link>
                                ) : (
                                    <Link
                                        href="/login"
                                        className="block px-3 py-2 text-sm"
                                        onClick={() => setOpen(false)}
                                    >
                                        {t('common.log_in')}
                                    </Link>
                                )}
                            </div>
                        </nav>
                    )}
                </header>
            )}

            <main id="main" className="flex-1">
                {children}
            </main>

            {showFooter && (
                <footer className="border-t border-site-border">
                    <div className="mx-auto flex w-full max-w-6xl flex-wrap items-center justify-between gap-4 px-4 py-6 text-sm text-site-muted sm:px-6">
                        <p>{site.footer_text || `© ${new Date().getFullYear()} ${site.site_title}`}</p>
                        <div className="flex flex-wrap items-center gap-4">
                            {footer.map((node) => (
                                <MenuLink key={node.id} node={node} className="hover:text-site-fg" />
                            ))}
                            <a href="/feed" className="hover:text-site-fg">
                                RSS
                            </a>
                        </div>
                    </div>
                </footer>
            )}

            <Toast />
        </div>
    );
}
