import { Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';
import Pagination from '@/components/Pagination';
import { useI18n } from '@/i18n';
import SiteLayout from '@/layouts/SiteLayout';
import { cn, isoDate, mediaUrl } from '@/lib/utils';
import type { Category, Paginated, Post, SharedProps } from '@/types';

interface Props {
    posts: Paginated<Post>;
    categories: Category[];
    filters: { q: string };
    archive: { kind: 'category' | 'tag'; name: string; description: string | null } | null;
}

function PostCard({ post, variant }: { post: Post; variant: 'list' | 'grid' }) {
    const { site } = usePage<SharedProps>().props;
    const { t, formatDate } = useI18n();
    const url = `/blog/${post.slug}`;

    return (
        <article
            className={cn(
                'flex gap-5',
                variant === 'grid'
                    ? 'flex-col rounded-lg border border-site-border bg-site-surface'
                    : 'flex-col sm:flex-row',
            )}
        >
            {post.featured_media && (
                <Link
                    href={url}
                    className={cn(
                        'block shrink-0 overflow-hidden',
                        variant === 'grid' ? 'aspect-[16/9] rounded-t-lg' : 'aspect-[4/3] w-full rounded-lg sm:w-56',
                    )}
                >
                    <img
                        src={mediaUrl(post.featured_media)}
                        alt={post.featured_media.alt ?? ''}
                        className="h-full w-full object-cover"
                        loading="lazy"
                    />
                </Link>
            )}
            <div
                className={cn(
                    'flex min-w-0 flex-1 flex-col gap-2',
                    variant === 'grid' && 'p-5 pt-0',
                    variant === 'grid' && !post.featured_media && 'pt-5',
                )}
            >
                {post.categories && post.categories.length > 0 && (
                    <p className="flex flex-wrap gap-2 text-xs font-medium tracking-wide text-accent uppercase">
                        {post.categories.map((category) => (
                            <Link key={category.id} href={`/category/${category.slug}`} className="hover:underline">
                                {category.name}
                            </Link>
                        ))}
                    </p>
                )}
                <h2 className="text-xl leading-snug">
                    <Link href={url} className="hover:text-accent">
                        {post.title}
                    </Link>
                </h2>
                {post.excerpt && <p className="text-site-muted">{post.excerpt}</p>}
                <p className="mt-auto flex flex-wrap gap-x-3 text-sm text-site-muted">
                    <time dateTime={isoDate(post.published_at)}>{formatDate(post.published_at)}</time>
                    {site.show_author && post.author && <span>{t('site.by_author', { name: post.author.name })}</span>}
                    {typeof post.comments_count === 'number' && site.comments_enabled && (
                        <span>{t('site.comment_count', { count: post.comments_count })}</span>
                    )}
                </p>
            </div>
        </article>
    );
}

export default function Blog({ posts, categories, filters, archive }: Props) {
    const { site, theme } = usePage<SharedProps>().props;
    const { t } = useI18n();
    const [query, setQuery] = useState(filters.q);
    const sidebar = theme.layout.blog === 'sidebar';
    const grid = theme.layout.blog === 'grid';

    const search = (event: React.FormEvent) => {
        event.preventDefault();
        router.get('/blog', query ? { q: query } : {}, { preserveState: true });
    };

    const heading = archive
        ? archive.name
        : filters.q
          ? t('site.search_results', { query: filters.q })
          : site.tagline || t('site.latest_posts');

    const searchForm = (
        <form onSubmit={search} role="search" className="flex gap-2">
            <input
                type="search"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                placeholder={t('site.search_posts')}
                aria-label={t('site.search_posts')}
                className="w-full rounded-md border border-site-border bg-site-bg px-3 py-2 text-sm focus:border-accent focus:outline-none"
            />
            <button type="submit" className="rounded-md bg-accent px-3 py-2 text-sm font-medium text-white">
                {t('common.search')}
            </button>
        </form>
    );

    return (
        <div
            className={cn(
                'mx-auto w-full px-4 py-10 sm:px-6',
                theme.layout.blog === 'centered' ? 'max-w-2xl' : 'max-w-6xl',
            )}
        >
            <header className="mb-8">
                {archive && (
                    <p className="text-xs font-medium tracking-wide text-accent uppercase">
                        {t(`site.archive.${archive.kind}`)}
                    </p>
                )}
                <h1 className="text-3xl tracking-tight">{heading}</h1>
                {archive?.description && <p className="mt-2 text-site-muted">{archive.description}</p>}
            </header>

            <div className={cn(sidebar && 'grid gap-10 lg:grid-cols-[minmax(0,1fr)_260px]')}>
                <section aria-label={t('site.posts_label')}>
                    {posts.data.length === 0 ? (
                        <p className="rounded-lg border border-dashed border-site-border p-10 text-center text-site-muted">
                            {t('site.nothing_published')}
                        </p>
                    ) : (
                        <div className={cn(grid ? 'grid gap-6 sm:grid-cols-2 lg:grid-cols-3' : 'flex flex-col gap-10')}>
                            {posts.data.map((post) => (
                                <PostCard key={post.id} post={post} variant={grid ? 'grid' : 'list'} />
                            ))}
                        </div>
                    )}
                    <Pagination paginator={posts} className="mt-10" />
                </section>

                {sidebar ? (
                    <aside className="flex flex-col gap-8" aria-label={t('site.sidebar')}>
                        <div>
                            <h2 className="mb-3 text-sm font-semibold tracking-wide uppercase">{t('common.search')}</h2>
                            {searchForm}
                        </div>
                        {categories.length > 0 && (
                            <nav aria-label={t('common.categories')}>
                                <h2 className="mb-3 text-sm font-semibold tracking-wide uppercase">
                                    {t('common.categories')}
                                </h2>
                                <ul className="flex flex-col gap-1.5 text-sm">
                                    {categories.map((category) => (
                                        <li key={category.id}>
                                            <Link href={`/category/${category.slug}`} className="hover:text-accent">
                                                {category.name}
                                            </Link>
                                        </li>
                                    ))}
                                </ul>
                            </nav>
                        )}
                    </aside>
                ) : (
                    <div className="mt-12 border-t border-site-border pt-6">
                        <div className="mb-4">{searchForm}</div>
                        {categories.length > 0 && (
                            <nav aria-label={t('common.categories')} className="flex flex-wrap gap-2 text-sm">
                                {categories.map((category) => (
                                    <Link
                                        key={category.id}
                                        href={`/category/${category.slug}`}
                                        className="rounded-full border border-site-border px-3 py-1 hover:border-accent hover:text-accent"
                                    >
                                        {category.name}
                                    </Link>
                                ))}
                            </nav>
                        )}
                    </div>
                )}
            </div>
        </div>
    );
}

Blog.layout = (page: React.ReactNode) => <SiteLayout>{page}</SiteLayout>;
