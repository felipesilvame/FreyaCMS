import { Link, usePage } from '@inertiajs/react';
import Icon from '@/components/Icon';
import type { IconName } from '@/components/Icon';
import { Badge, Card, EmptyState, LinkButton, PageHeader } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { useI18n } from '@/i18n';
import type { Comment, Post, SharedProps } from '@/types';

interface Props {
    stats: {
        posts: number;
        published: number;
        drafts: number;
        pending: number;
        scheduled: number;
        pages: number;
        media: number;
        comments_pending: number;
    };
    recent_posts: Post[];
    recent_comments: Comment[];
}

function editUrl(post: Post): string {
    return post.kind === 'page' ? `/admin/pages/${post.id}/edit` : `/admin/posts/${post.id}/edit`;
}

export default function Dashboard({ stats, recent_posts, recent_comments }: Props) {
    const { auth } = usePage<SharedProps>().props;
    const { t, rich, formatDate } = useI18n();
    const can = auth.can;

    const tiles = [
        can.posts && { label: t('dashboard.tiles.posts'), value: stats.posts, href: '/admin/posts', icon: 'posts' },
        can.posts && {
            label: t('dashboard.tiles.published'),
            value: stats.published,
            href: '/admin/posts?status=published',
            icon: 'published',
        },
        can.posts && {
            label: t('dashboard.tiles.drafts'),
            value: stats.drafts,
            href: '/admin/posts?status=draft',
            icon: 'draft',
        },
        can.posts && {
            label: t('dashboard.tiles.pending'),
            value: stats.pending,
            href: '/admin/posts?status=pending',
            icon: 'pending',
        },
        can.posts && {
            label: t('dashboard.tiles.scheduled'),
            value: stats.scheduled,
            href: '/admin/posts?status=scheduled',
            icon: 'scheduled',
        },
        can.pages && { label: t('dashboard.tiles.pages'), value: stats.pages, href: '/admin/pages', icon: 'pages' },
        can.media && { label: t('dashboard.tiles.media'), value: stats.media, href: '/admin/media', icon: 'media' },
        can.comments && {
            label: t('dashboard.tiles.comments_pending'),
            value: stats.comments_pending,
            href: '/admin/comments?status=pending',
            icon: 'comments',
        },
    ].filter((tile): tile is { label: string; value: number; href: string; icon: IconName } => Boolean(tile));

    return (
        <>
            <PageHeader
                title={t('dashboard.welcome', { name: auth.user?.name ?? '' })}
                description={t('dashboard.intro')}
                actions={
                    can.create_posts ? (
                        <LinkButton href="/admin/posts/create">
                            <Icon name="add" className="size-4" />
                            {t('dashboard.new_post')}
                        </LinkButton>
                    ) : undefined
                }
            />

            {tiles.length > 0 && (
                <div className="mb-6 grid grid-cols-2 gap-3 md:grid-cols-4">
                    {tiles.map((tile) => (
                        <Link
                            key={tile.href}
                            href={tile.href}
                            className="flex items-start justify-between gap-3 rounded-lg border border-slate-200 bg-white p-4 shadow-sm transition hover:border-slate-400"
                        >
                            <span>
                                <span className="block text-xs font-medium text-slate-500 uppercase">{tile.label}</span>
                                <span className="mt-1 block text-2xl font-semibold text-slate-900">{tile.value}</span>
                            </span>
                            <span className="rounded-md bg-slate-100 p-2 text-slate-500">
                                <Icon name={tile.icon} />
                            </span>
                        </Link>
                    ))}
                </div>
            )}

            {!can.posts && (
                <Card title={t('dashboard.account')}>
                    <p className="text-sm text-slate-600">
                        {rich('dashboard.subscriber_notice', {
                            link: (chunk) => (
                                <Link href="/admin/profile" className="underline">
                                    {chunk}
                                </Link>
                            ),
                        })}
                    </p>
                </Card>
            )}

            <div className="grid gap-6 lg:grid-cols-2">
                {can.posts && (
                    <Card title={t('dashboard.recent_activity')}>
                        {recent_posts.length === 0 ? (
                            <EmptyState title={t('dashboard.no_posts')}>{t('dashboard.no_posts_hint')}</EmptyState>
                        ) : (
                            <ul className="divide-y divide-slate-100">
                                {recent_posts.map((post) => (
                                    <li key={post.id} className="flex items-center justify-between gap-3 py-2.5">
                                        <div className="min-w-0">
                                            <Link
                                                href={editUrl(post)}
                                                className="block truncate text-sm font-medium text-slate-900 hover:underline"
                                            >
                                                {post.title}
                                            </Link>
                                            <p className="text-xs text-slate-500">
                                                {post.author?.name} · {formatDate(post.updated_at, true)}
                                            </p>
                                        </div>
                                        <div className="flex shrink-0 gap-1">
                                            <Badge value={post.kind} />
                                            <Badge value={post.status} />
                                        </div>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </Card>
                )}

                {can.comments && (
                    <Card title={t('dashboard.recent_comments')}>
                        {recent_comments.length === 0 ? (
                            <EmptyState title={t('dashboard.no_comments')} />
                        ) : (
                            <ul className="divide-y divide-slate-100">
                                {recent_comments.map((comment) => (
                                    <li key={comment.id} className="py-2.5">
                                        <p className="text-sm text-slate-500">
                                            {rich(
                                                'dashboard.comment_on',
                                                {
                                                    author: (chunk) => (
                                                        <span className="font-medium text-slate-800">{chunk}</span>
                                                    ),
                                                    post: (chunk) => (
                                                        <span className="font-medium text-slate-800">{chunk}</span>
                                                    ),
                                                },
                                                { author: comment.author_name, post: comment.post?.title ?? '' },
                                            )}
                                        </p>
                                        <p className="mt-0.5 line-clamp-2 text-sm text-slate-600">{comment.body}</p>
                                        <div className="mt-1 flex items-center gap-2 text-xs text-slate-500">
                                            <Badge value={comment.status} />
                                            {formatDate(comment.created_at, true)}
                                        </div>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </Card>
                )}
            </div>
        </>
    );
}

Dashboard.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
