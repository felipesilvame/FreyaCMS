import { usePage } from '@inertiajs/react';
import BlockRenderer from '@/components/BlockRenderer';
import PluginHtml from '@/components/PluginHtml';
import { useI18n } from '@/i18n';
import SiteLayout from '@/layouts/SiteLayout';
import { cn, contentWidth } from '@/lib/utils';
import type { Block, ContentWidth, SharedProps } from '@/types';

interface Props {
    plugin: { slug: string; version: string };
    /** `blocks` is set when a page template frames the page: the plugin's markup is one of them. */
    page: { title: string; html: string; blocks: Block[] | null; show_title: boolean; width: ContentWidth };
}

/** A page a plugin serves under its own address, such as a shop's cart, drawn inside the site's theme. */
export default function PluginPage({ plugin, page }: Props) {
    const { site, errors } = usePage<SharedProps & { errors?: Record<string, string> }>().props;
    const { t } = useI18n();
    const problems = Object.values(errors ?? {}).filter((message) => typeof message === 'string');

    return (
        <article
            className={cn('mx-auto w-full px-4 py-10 sm:px-6', contentWidth({ content_width: page.width }, site.theme))}
        >
            {/* React hoists the stylesheet into <head> and loads each plugin's only once per page. */}
            <link
                rel="stylesheet"
                href={`/plugins/${plugin.slug}/style.css?v=${encodeURIComponent(plugin.version)}`}
                precedence="default"
            />

            <h1
                className={cn(
                    'mb-8 text-4xl leading-tight font-semibold tracking-tight',
                    !page.show_title && 'sr-only',
                )}
            >
                {page.title}
            </h1>

            {problems.length > 0 && (
                <div
                    role="alert"
                    className="mb-6 rounded-md border border-red-300 bg-red-50 px-4 py-3 text-sm text-red-800"
                >
                    <p className="font-medium">{t('site.plugin_errors')}</p>
                    <ul className="mt-1 list-disc pl-5">
                        {problems.map((message) => (
                            <li key={message}>{message}</li>
                        ))}
                    </ul>
                </div>
            )}

            {page.blocks ? (
                <BlockRenderer blocks={page.blocks} interactive />
            ) : (
                <PluginHtml className={`plugin-page plugin-${plugin.slug}`} html={page.html} />
            )}
        </article>
    );
}

PluginPage.layout = (page: React.ReactNode) => <SiteLayout>{page}</SiteLayout>;
