import { Link, usePage } from '@inertiajs/react';
import { Badge, Card, EmptyState, LinkButton, PageHeader } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { formatDate } from '@/lib/utils';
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
    const can = auth.can;

    const tiles = [
        can.posts && { label: 'Posts', value: stats.posts, href: '/admin/posts' },
        can.posts && { label: 'Published', value: stats.published, href: '/admin/posts?status=published' },
        can.posts && { label: 'Drafts', value: stats.drafts, href: '/admin/posts?status=draft' },
        can.posts && { label: 'Pending review', value: stats.pending, href: '/admin/posts?status=pending' },
        can.posts && { label: 'Scheduled', value: stats.scheduled, href: '/admin/posts?status=scheduled' },
        can.pages && { label: 'Pages', value: stats.pages, href: '/admin/pages' },
        can.media && { label: 'Media files', value: stats.media, href: '/admin/media' },
        can.comments && {
            label: 'Comments awaiting',
            value: stats.comments_pending,
            href: '/admin/comments?status=pending',
        },
    ].filter((tile): tile is { label: string; value: number; href: string } => Boolean(tile));

    return (
        <>
            <PageHeader
                title={`Welcome back, ${auth.user?.name ?? ''}`}
                description="Here is what is happening on your site."
                actions={can.create_posts ? <LinkButton href="/admin/posts/create">New post</LinkButton> : undefined}
            />

            {tiles.length > 0 && (
                <div className="mb-6 grid grid-cols-2 gap-3 md:grid-cols-4">
                    {tiles.map((tile) => (
                        <Link
                            key={tile.label}
                            href={tile.href}
                            className="rounded-lg border border-slate-200 bg-white p-4 shadow-sm transition hover:border-slate-400"
                        >
                            <p className="text-xs font-medium text-slate-500 uppercase">{tile.label}</p>
                            <p className="mt-1 text-2xl font-semibold text-slate-900">{tile.value}</p>
                        </Link>
                    ))}
                </div>
            )}

            {!can.posts && (
                <Card title="Your account">
                    <p className="text-sm text-slate-600">
                        You are signed in as a subscriber. You can comment on posts and{' '}
                        <Link href="/admin/profile" className="underline">
                            update your profile
                        </Link>
                        . An administrator can grant you a writing role.
                    </p>
                </Card>
            )}

            <div className="grid gap-6 lg:grid-cols-2">
                {can.posts && (
                    <Card title="Recent activity">
                        {recent_posts.length === 0 ? (
                            <EmptyState title="No posts yet">Write your first post to see it here.</EmptyState>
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
                    <Card title="Recent comments">
                        {recent_comments.length === 0 ? (
                            <EmptyState title="No comments yet" />
                        ) : (
                            <ul className="divide-y divide-slate-100">
                                {recent_comments.map((comment) => (
                                    <li key={comment.id} className="py-2.5">
                                        <p className="text-sm text-slate-800">
                                            <span className="font-medium">{comment.author_name}</span>
                                            <span className="text-slate-500"> on </span>
                                            <span className="font-medium">{comment.post?.title}</span>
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
