import { Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';
import Pagination from '@/components/Pagination';
import { Badge, Button, EmptyState, Input, LinkButton, PageHeader } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { cn, formatDate } from '@/lib/utils';
import type { Paginated, Post, PostKind, PostStatus, SharedProps } from '@/types';

interface Props {
    posts: Paginated<Post>;
    counts: Record<'all' | PostStatus, number>;
    filters: { status: PostStatus | null; q: string };
    kind: PostKind;
}

const tabs: { key: 'all' | PostStatus; label: string }[] = [
    { key: 'all', label: 'All' },
    { key: 'published', label: 'Published' },
    { key: 'scheduled', label: 'Scheduled' },
    { key: 'pending', label: 'Pending' },
    { key: 'draft', label: 'Drafts' },
    { key: 'trash', label: 'Trash' },
];

export default function Index({ posts, counts, filters, kind }: Props) {
    const { auth } = usePage<SharedProps>().props;
    const base = kind === 'page' ? '/admin/pages' : '/admin/posts';
    const noun = kind === 'page' ? 'page' : 'post';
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
                title={kind === 'page' ? 'Pages' : 'Posts'}
                description={
                    kind === 'page' ? 'Static pages such as About or Contact.' : 'Time-ordered articles for your blog.'
                }
                actions={canCreate ? <LinkButton href={`${base}/create`}>New {noun}</LinkButton> : undefined}
            />

            <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
                <nav className="flex flex-wrap gap-1 text-sm" aria-label="Status">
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
                            {tab.label} <span className="opacity-70">({counts[tab.key] ?? 0})</span>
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
                        placeholder={`Search ${noun}s…`}
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        className="w-56"
                    />
                    <Button variant="secondary" type="submit">
                        Search
                    </Button>
                </form>
            </div>

            {posts.data.length === 0 ? (
                <EmptyState title={`No ${noun}s here`}>
                    {canCreate && (
                        <Link href={`${base}/create`} className="underline">
                            Create one
                        </Link>
                    )}
                </EmptyState>
            ) : (
                <div className="overflow-x-auto rounded-lg border border-slate-200 bg-white shadow-sm">
                    <table className="w-full text-left text-sm">
                        <thead className="bg-slate-50 text-xs text-slate-500 uppercase">
                            <tr>
                                <th className="px-4 py-2.5 font-medium">Title</th>
                                <th className="px-4 py-2.5 font-medium">Author</th>
                                {kind === 'post' && <th className="px-4 py-2.5 font-medium">Categories</th>}
                                <th className="px-4 py-2.5 font-medium">Status</th>
                                <th className="px-4 py-2.5 font-medium">Date</th>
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
                                        {post.status === 'published' ? (
                                            <a
                                                href={publicUrl(post)}
                                                target="_blank"
                                                rel="noreferrer"
                                                className="text-xs text-slate-500 hover:text-slate-900"
                                            >
                                                View ↗
                                            </a>
                                        ) : (
                                            <a
                                                href={`/admin/posts/${post.id}/preview`}
                                                target="_blank"
                                                rel="noreferrer"
                                                className="text-xs text-slate-500 hover:text-slate-900"
                                            >
                                                Preview ↗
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
