import { Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';
import Pagination from '@/components/Pagination';
import Icon from '@/components/Icon';
import { Badge, Button, EmptyState, Input, LinkButton, PageHeader } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { useI18n } from '@/i18n';
import type { MessageKey } from '@/i18n';
import { cn } from '@/lib/utils';
import type { Paginated, Post, PostKind, PostStatus, SharedProps } from '@/types';

interface Props {
    posts: Paginated<Post>;
    counts: Record<'all' | PostStatus, number>;
    filters: { status: PostStatus | null; q: string };
    kind: PostKind;
}

const tabs: { key: 'all' | PostStatus; label: MessageKey }[] = [
    { key: 'all', label: 'posts.tabs.all' },
    { key: 'published', label: 'posts.tabs.published' },
    { key: 'scheduled', label: 'posts.tabs.scheduled' },
    { key: 'pending', label: 'posts.tabs.pending' },
    { key: 'draft', label: 'posts.tabs.draft' },
    { key: 'trash', label: 'posts.tabs.trash' },
];

export default function Index({ posts, counts, filters, kind }: Props) {
    const { auth, site } = usePage<SharedProps>().props;
    const { t, formatDate } = useI18n();
    const base = kind === 'page' ? '/admin/pages' : '/admin/posts';
    const [query, setQuery] = useState(filters.q);
    const canCreate = kind === 'page' ? auth.can.pages : auth.can.create_posts;

    const visit = (status: 'all' | PostStatus | null, q: string) => {
        const params: Record<string, string> = {};
        if (status && status !== 'all') params.status = status;
        if (q) params.q = q;
        router.get(base, params, { preserveState: true, replace: true });
    };

    const current = filters.status ?? 'all';

    const publicUrl = (post: Post) => (post.kind === 'page' ? `/${post.slug}` : `/blog/${post.slug}`);

    return (
        <>
            <PageHeader
                title={t(`posts.${kind}.title`)}
                description={t(`posts.${kind}.intro`)}
                actions={
                    canCreate ? (
                        <LinkButton href={`${base}/create`}>
                            <Icon name="add" className="size-4" />
                            {t(`posts.${kind}.new`)}
                        </LinkButton>
                    ) : undefined
                }
            />

            <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
                <nav className="flex flex-wrap gap-1 text-sm" aria-label={t('common.status')}>
                    {tabs.map((tab) => (
                        <button
                            key={tab.key}
                            type="button"
                            onClick={() => visit(tab.key, query)}
                            className={cn(
                                'rounded-md px-3 py-1.5',
                                current === tab.key ? 'bg-slate-900 text-white' : 'text-slate-600 hover:bg-slate-200',
                            )}
                        >
                            {t(tab.label)} <span className="opacity-70">({counts[tab.key] ?? 0})</span>
                        </button>
                    ))}
                </nav>
                <form
                    onSubmit={(event) => {
                        event.preventDefault();
                        visit(current, query);
                    }}
                    className="flex gap-2"
                >
                    <Input
                        type="search"
                        placeholder={t(`posts.${kind}.search`)}
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        className="w-56"
                    />
                    <Button variant="secondary" type="submit">
                        {t('common.search')}
                    </Button>
                </form>
            </div>

            {posts.data.length === 0 ? (
                <EmptyState title={t(`posts.${kind}.empty`)}>
                    {canCreate && (
                        <Link href={`${base}/create`} className="underline">
                            {t('common.create_one')}
                        </Link>
                    )}
                </EmptyState>
            ) : (
                <div className="overflow-x-auto rounded-lg border border-slate-200 bg-white shadow-sm">
                    <table className="w-full text-left text-sm">
                        <thead className="bg-slate-50 text-xs text-slate-500 uppercase">
                            <tr>
                                <th className="px-4 py-2.5 font-medium">{t('common.title')}</th>
                                <th className="px-4 py-2.5 font-medium">{t('common.author')}</th>
                                {kind === 'post' && (
                                    <th className="px-4 py-2.5 font-medium">{t('common.categories')}</th>
                                )}
                                <th className="px-4 py-2.5 font-medium">{t('common.status')}</th>
                                <th className="px-4 py-2.5 font-medium">{t('common.date')}</th>
                                <th className="px-4 py-2.5" />
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100">
                            {posts.data.map((post) => (
                                <tr key={post.id} className="hover:bg-slate-50">
                                    <td className="px-4 py-3">
                                        <Link
                                            href={`${base}/${post.id}/edit`}
                                            className="font-medium text-slate-900 hover:underline"
                                        >
                                            {post.title}
                                        </Link>
                                        {post.kind === 'page' && post.id === site.front_page_id && (
                                            <span className="ml-2 rounded bg-slate-100 px-1.5 py-0.5 text-xs font-medium text-slate-600">
                                                {t('settings.front_page')}
                                            </span>
                                        )}
                                        {post.is_template && (
                                            <span className="ml-2 rounded bg-slate-100 px-1.5 py-0.5 text-xs font-medium text-slate-600">
                                                {t('posts.template.badge')}
                                            </span>
                                        )}
                                        <p className="text-xs text-slate-400">
                                            /{post.kind === 'page' ? '' : 'blog/'}
                                            {post.slug}
                                        </p>
                                    </td>
                                    <td className="px-4 py-3 text-slate-600">{post.author?.name}</td>
                                    {kind === 'post' && (
                                        <td className="px-4 py-3 text-slate-600">
                                            {post.categories?.map((category) => category.name).join(', ') || '—'}
                                        </td>
                                    )}
                                    <td className="px-4 py-3">
                                        <Badge value={post.status} />
                                    </td>
                                    <td className="px-4 py-3 text-slate-600">
                                        {post.status === 'published' || post.status === 'scheduled'
                                            ? formatDate(post.published_at, true)
                                            : formatDate(post.updated_at, true)}
                                    </td>
                                    <td className="px-4 py-3 text-right whitespace-nowrap">
                                        {post.status === 'published' && !post.is_template ? (
                                            <a
                                                href={publicUrl(post)}
                                                target="_blank"
                                                rel="noreferrer"
                                                className="text-xs text-slate-500 hover:text-slate-900"
                                            >
                                                {t('posts.view')} ↗
                                            </a>
                                        ) : (
                                            <a
                                                href={`/admin/posts/${post.id}/preview`}
                                                target="_blank"
                                                rel="noreferrer"
                                                className="text-xs text-slate-500 hover:text-slate-900"
                                            >
                                                {t('posts.preview')} ↗
                                            </a>
                                        )}
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            )}

            <Pagination paginator={posts} className="mt-4" />
        </>
    );
}

Index.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
