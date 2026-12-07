import { Link, router } from '@inertiajs/react';
import { useState } from 'react';
import BlockRenderer from '@/components/BlockRenderer';
import { Button, Card, EmptyState, PageHeader } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { cn, formatDate } from '@/lib/utils';
import type { Post, PostRevision } from '@/types';

interface Props {
    post: Post;
    revisions: PostRevision[];
    can_restore: boolean;
}

export default function Revisions({ post, revisions, can_restore }: Props) {
    const [selected, setSelected] = useState<PostRevision | null>(revisions[0] ?? null);
    const editUrl = post.kind === 'page' ? `/admin/pages/${post.id}/edit` : `/admin/posts/${post.id}/edit`;

    const restore = (revision: PostRevision) => {
        if (window.confirm('Restore this revision? The current content is saved as a new revision first.')) {
            router.put(`/admin/posts/${post.id}/revisions/${revision.id}`);
        }
    };

    return (
        <>
            <PageHeader
                title={`Revisions: ${post.title}`}
                description="Every save keeps the previous version. Pick one to compare and roll back."
                actions={
                    <Link href={editUrl} className="text-sm text-slate-600 underline">
                        Back to editor
                    </Link>
                }
            />

            {revisions.length === 0 ? (
                <EmptyState title="No revisions yet">Revisions appear after the content changes.</EmptyState>
            ) : (
                <div className="grid gap-6 lg:grid-cols-[280px_minmax(0,1fr)]">
                    <ol className="flex flex-col gap-1">
                        {revisions.map((revision, index) => (
                            <li key={revision.id}>
                                <button
                                    type="button"
                                    onClick={() => setSelected(revision)}
                                    className={cn(
                                        'w-full rounded-md border px-3 py-2 text-left text-sm',
                                        selected?.id === revision.id
                                            ? 'border-slate-900 bg-white shadow-sm'
                                            : 'border-transparent hover:bg-slate-100',
                                    )}
                                >
                                    <span className="block font-medium text-slate-900">
                                        {index === 0 ? 'Latest revision' : `Revision ${revisions.length - index}`}
                                    </span>
                                    <span className="block text-xs text-slate-500">
                                        {revision.user?.name ?? 'Unknown'} · {formatDate(revision.created_at, true)}
                                    </span>
                                </button>
                            </li>
                        ))}
                    </ol>

                    {selected && (
                        <Card
                            title={selected.title}
                            actions={
                                can_restore ? (
                                    <Button variant="secondary" onClick={() => restore(selected)}>
                                        Restore this revision
                                    </Button>
                                ) : undefined
                            }
                        >
                            <div className="grid gap-6 md:grid-cols-2">
                                <div>
                                    <h3 className="mb-2 text-xs font-semibold text-slate-500 uppercase">
                                        This revision
                                    </h3>
                                    {selected.excerpt && (
                                        <p className="mb-3 text-sm text-slate-500 italic">{selected.excerpt}</p>
                                    )}
                                    <div data-theme="classic" className="rounded-md border border-slate-200 p-4">
                                        <BlockRenderer blocks={selected.blocks} />
                                    </div>
                                </div>
                                <div>
                                    <h3 className="mb-2 text-xs font-semibold text-slate-500 uppercase">
                                        Current content
                                    </h3>
                                    {post.excerpt && (
                                        <p className="mb-3 text-sm text-slate-500 italic">{post.excerpt}</p>
                                    )}
                                    <div data-theme="classic" className="rounded-md border border-slate-200 p-4">
                                        <BlockRenderer blocks={post.blocks} />
                                    </div>
                                </div>
                            </div>
                        </Card>
                    )}
                </div>
            )}
        </>
    );
}

Revisions.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
