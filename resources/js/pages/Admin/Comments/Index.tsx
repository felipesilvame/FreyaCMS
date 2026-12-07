import { Link, router } from '@inertiajs/react';
import { useState } from 'react';
import Pagination from '@/components/Pagination';
import { Badge, Button, EmptyState, Input, PageHeader } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { useI18n } from '@/i18n';
import type { MessageKey } from '@/i18n';
import { cn } from '@/lib/utils';
import type { Comment, CommentStatus, Paginated, Post } from '@/types';

interface Props {
    comments: Paginated<Comment>;
    filters: { status: CommentStatus | null; q: string };
    counts: Record<CommentStatus, number>;
}

const tabs: { key: CommentStatus | null; label: MessageKey }[] = [
    { key: null, label: 'common.all' },
    { key: 'pending', label: 'status.pending' },
    { key: 'approved', label: 'status.approved' },
    { key: 'spam', label: 'status.spam' },
    { key: 'trash', label: 'status.trash' },
];

function postUrl(post: Post | undefined): string {
    if (!post) {
        return '/';
    }

    return post.kind === 'page' ? `/${post.slug}` : `/blog/${post.slug}`;
}

export default function Index({ comments, filters, counts }: Props) {
    const { t, rich, formatDate } = useI18n();
    const [query, setQuery] = useState(filters.q);

    const visit = (status: CommentStatus | null, q: string) => {
        const params: Record<string, string> = {};
        if (status) params.status = status;
        if (q) params.q = q;
        router.get('/admin/comments', params, { preserveState: true, replace: true });
    };

    const moderate = (comment: Comment, status: CommentStatus) =>
        router.put(`/admin/comments/${comment.id}`, { status }, { preserveScroll: true });

    const destroy = (comment: Comment) => {
        if (window.confirm(t('comments.confirm_delete'))) {
            router.delete(`/admin/comments/${comment.id}`, { preserveScroll: true });
        }
    };

    return (
        <>
            <PageHeader title={t('comments.title')} description={t('comments.intro')} />

            <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
                <nav className="flex flex-wrap gap-1 text-sm" aria-label={t('common.status')}>
                    {tabs.map((tab) => (
                        <button
                            key={tab.key ?? 'all'}
                            type="button"
                            onClick={() => visit(tab.key, query)}
                            className={cn(
                                'rounded-md px-3 py-1.5',
                                filters.status === tab.key
                                    ? 'bg-slate-900 text-white'
                                    : 'text-slate-600 hover:bg-slate-200',
                            )}
                        >
                            {t(tab.label)}
                            {tab.key && <span className="opacity-70"> ({counts[tab.key] ?? 0})</span>}
                        </button>
                    ))}
                </nav>
                <form
                    onSubmit={(event) => {
                        event.preventDefault();
                        visit(filters.status, query);
                    }}
                    className="flex gap-2"
                >
                    <Input
                        type="search"
                        placeholder={t('comments.search')}
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        className="w-56"
                    />
                    <Button variant="secondary" type="submit">
                        {t('common.search')}
                    </Button>
                </form>
            </div>

            {comments.data.length === 0 ? (
                <EmptyState title={t('comments.empty')} />
            ) : (
                <ul className="flex flex-col gap-3">
                    {comments.data.map((comment) => (
                        <li key={comment.id} className="rounded-lg border border-slate-200 bg-white p-4 shadow-sm">
                            <div className="flex flex-wrap items-start justify-between gap-3">
                                <div className="min-w-0">
                                    <p className="text-sm">
                                        <span className="font-medium text-slate-900">{comment.author_name}</span>
                                        {comment.author_email && (
                                            <span className="text-slate-500"> · {comment.author_email}</span>
                                        )}
                                        {comment.user && <Badge value={comment.user.role} className="ml-2" />}
                                    </p>
                                    <p className="text-xs text-slate-500">
                                        {comment.post
                                            ? rich(
                                                  'comments.posted_on',
                                                  {
                                                      post: (chunk) => (
                                                          <Link href={postUrl(comment.post)} className="underline">
                                                              {chunk}
                                                          </Link>
                                                      ),
                                                  },
                                                  {
                                                      date: formatDate(comment.created_at, true),
                                                      title: comment.post.title,
                                                  },
                                              )
                                            : formatDate(comment.created_at, true)}
                                    </p>
                                </div>
                                <Badge value={comment.status} />
                            </div>
                            <p className="mt-3 text-sm whitespace-pre-line text-slate-800">{comment.body}</p>
                            <div className="mt-3 flex flex-wrap gap-3 text-xs">
                                {comment.status !== 'approved' && (
                                    <button
                                        type="button"
                                        onClick={() => moderate(comment, 'approved')}
                                        className="text-emerald-700 hover:underline"
                                    >
                                        {t('comments.approve')}
                                    </button>
                                )}
                                {comment.status !== 'pending' && (
                                    <button
                                        type="button"
                                        onClick={() => moderate(comment, 'pending')}
                                        className="text-amber-700 hover:underline"
                                    >
                                        {t('comments.hold')}
                                    </button>
                                )}
                                {comment.status !== 'spam' && (
                                    <button
                                        type="button"
                                        onClick={() => moderate(comment, 'spam')}
                                        className="text-slate-600 hover:underline"
                                    >
                                        {t('comments.spam')}
                                    </button>
                                )}
                                {comment.status !== 'trash' && (
                                    <button
                                        type="button"
                                        onClick={() => moderate(comment, 'trash')}
                                        className="text-slate-600 hover:underline"
                                    >
                                        {t('comments.trash')}
                                    </button>
                                )}
                                <button
                                    type="button"
                                    onClick={() => destroy(comment)}
                                    className="text-red-600 hover:underline"
                                >
                                    {t('common.delete_permanently')}
                                </button>
                            </div>
                        </li>
                    ))}
                </ul>
            )}

            <Pagination paginator={comments} className="mt-4" />
        </>
    );
}

Index.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
