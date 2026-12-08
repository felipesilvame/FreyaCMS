import { Form, Link, usePage } from '@inertiajs/react';
import { useState } from 'react';
import BlockRenderer from '@/components/BlockRenderer';
import { useI18n } from '@/i18n';
import SiteLayout from '@/layouts/SiteLayout';
import { cn, contentWidth, isoDate, mediaUrl } from '@/lib/utils';
import type { Comment, Post, SharedProps } from '@/types';

interface Props {
    post: Post;
    comments: Comment[];
    comments_open: boolean;
    comments_closed_notice: boolean;
    can_comment: boolean;
    preview: boolean;
}

const inputClass =
    'w-full rounded-md border border-site-border bg-site-bg px-3 py-2 text-sm focus:border-accent focus:outline-none';

function CommentForm({ post, parentId, onDone }: { post: Post; parentId: number | null; onDone?: () => void }) {
    const { auth } = usePage<SharedProps>().props;
    const { t } = useI18n();

    return (
        <Form
            action={`/posts/${post.id}/comments`}
            method="post"
            resetOnSuccess
            onSuccess={onDone}
            options={{ preserveScroll: true }}
            className="flex flex-col gap-3"
        >
            {({ errors, processing }) => (
                <>
                    {parentId && <input type="hidden" name="parent_id" value={parentId} />}
                    {/* Honeypot: real visitors never see or fill this field. */}
                    <div className="hidden" aria-hidden="true">
                        <label>
                            {t('site.form.website')}{' '}
                            <input type="text" name="website" tabIndex={-1} autoComplete="off" />
                        </label>
                    </div>
                    {!auth.user && (
                        <div className="grid gap-3 sm:grid-cols-2">
                            <label className="flex flex-col gap-1 text-sm">
                                {t('common.name')}
                                <input name="author_name" required className={inputClass} />
                                {errors.author_name && (
                                    <span className="text-xs text-red-600">{errors.author_name}</span>
                                )}
                            </label>
                            <label className="flex flex-col gap-1 text-sm">
                                {t('common.email')}{' '}
                                <span className="text-xs text-site-muted">{t('site.form.not_published')}</span>
                                <input type="email" name="author_email" className={inputClass} />
                                {errors.author_email && (
                                    <span className="text-xs text-red-600">{errors.author_email}</span>
                                )}
                            </label>
                            <label className="flex flex-col gap-1 text-sm sm:col-span-2">
                                {t('site.form.website')}{' '}
                                <span className="text-xs text-site-muted">{t('site.form.optional')}</span>
                                <input type="url" name="author_url" className={inputClass} />
                                {errors.author_url && <span className="text-xs text-red-600">{errors.author_url}</span>}
                            </label>
                        </div>
                    )}
                    <label className="flex flex-col gap-1 text-sm">
                        {parentId ? t('site.form.reply') : t('site.form.comment')}
                        <textarea name="body" required rows={4} className={inputClass} />
                        {errors.body && <span className="text-xs text-red-600">{errors.body}</span>}
                    </label>
                    {errors.parent_id && <p className="text-xs text-red-600">{errors.parent_id}</p>}
                    <div className="flex gap-2">
                        <button
                            type="submit"
                            disabled={processing}
                            className="rounded-md bg-accent px-4 py-2 text-sm font-medium text-white disabled:opacity-60"
                        >
                            {processing
                                ? t('site.form.posting')
                                : parentId
                                  ? t('site.form.post_reply')
                                  : t('site.form.post_comment')}
                        </button>
                        {onDone && (
                            <button type="button" onClick={onDone} className="px-3 py-2 text-sm text-site-muted">
                                {t('common.cancel')}
                            </button>
                        )}
                    </div>
                </>
            )}
        </Form>
    );
}

function CommentItem({
    comment,
    replies,
    post,
    canComment,
}: {
    comment: Comment;
    replies: Comment[];
    post: Post;
    canComment: boolean;
}) {
    const { t, formatDate } = useI18n();
    const [replying, setReplying] = useState(false);

    return (
        <li className="flex flex-col gap-3">
            <article className="rounded-lg border border-site-border bg-site-surface p-4">
                <header className="flex flex-wrap items-baseline justify-between gap-2 text-sm">
                    <span className="font-semibold">
                        {comment.author_url ? (
                            <a
                                href={comment.author_url}
                                rel="nofollow noopener noreferrer"
                                target="_blank"
                                className="hover:text-accent"
                            >
                                {comment.author_name}
                            </a>
                        ) : (
                            comment.author_name
                        )}
                        {comment.user && comment.user.role !== 'subscriber' && (
                            <span className="ml-2 rounded bg-accent/10 px-1.5 py-0.5 text-xs text-accent">
                                {t('site.staff')}
                            </span>
                        )}
                    </span>
                    <time dateTime={isoDate(comment.created_at)} className="text-xs text-site-muted">
                        {formatDate(comment.created_at, true)}
                    </time>
                </header>
                <p className="mt-2 text-sm leading-relaxed whitespace-pre-line">{comment.body}</p>
                {canComment && !replying && (
                    <button
                        type="button"
                        onClick={() => setReplying(true)}
                        className="mt-2 text-xs font-medium text-accent hover:underline"
                    >
                        {t('site.reply')}
                    </button>
                )}
                {replying && (
                    <div className="mt-3">
                        <CommentForm post={post} parentId={comment.id} onDone={() => setReplying(false)} />
                    </div>
                )}
            </article>
            {replies.length > 0 && (
                <ul className="ml-6 flex flex-col gap-3 border-l-2 border-site-border pl-4 sm:ml-10">
                    {replies.map((reply) => (
                        <CommentItem key={reply.id} comment={reply} replies={[]} post={post} canComment={false} />
                    ))}
                </ul>
            )}
        </li>
    );
}

export default function PostPage({
    post,
    comments,
    comments_open,
    can_comment,
    comments_closed_notice,
    preview,
}: Props) {
    const { site, auth } = usePage<SharedProps>().props;
    const { t, rich, formatDate } = useI18n();
    const isPage = post.kind === 'page';
    const topLevel = comments.filter((comment) => comment.parent_id === null);
    const repliesOf = (parent: Comment) => comments.filter((comment) => comment.parent_id === parent.id);
    const showDiscussion = site.comments_enabled && (comments_open || comments.length > 0);
    const editUrl = isPage ? `/admin/pages/${post.id}/edit` : `/admin/posts/${post.id}/edit`;

    return (
        <article className={cn('mx-auto w-full px-4 py-10 sm:px-6', contentWidth(post, site.theme))}>
            {preview && (
                <div className="mb-6 flex flex-wrap items-center justify-between gap-2 rounded-md border border-amber-300 bg-amber-50 px-4 py-2 text-sm text-amber-900">
                    <span>
                        {rich(
                            isPage ? 'site.preview_page' : 'site.preview_post',
                            { status: (chunk) => <strong>{chunk}</strong> },
                            { status: t(`status.${post.status}`).toLowerCase() },
                        )}
                    </span>
                    <Link href={editUrl} className="font-medium underline">
                        {t('common.back_to_editor')}
                    </Link>
                </div>
            )}

            <header className="mb-8">
                {!isPage && post.categories && post.categories.length > 0 && (
                    <p className="mb-3 flex flex-wrap gap-2 text-xs font-medium tracking-wide text-accent uppercase">
                        {post.categories.map((category) => (
                            <Link key={category.id} href={`/category/${category.slug}`} className="hover:underline">
                                {category.name}
                            </Link>
                        ))}
                    </p>
                )}
                <h1
                    className={cn('text-4xl leading-tight font-semibold tracking-tight', !post.show_title && 'sr-only')}
                >
                    {post.title}
                </h1>
                {!isPage && (
                    <p className="mt-3 flex flex-wrap gap-x-3 text-sm text-site-muted">
                        <time dateTime={isoDate(post.published_at ?? post.updated_at)}>
                            {formatDate(post.published_at ?? post.updated_at)}
                        </time>
                        {site.show_author && post.author && (
                            <span rel="author">{t('site.by_author', { name: post.author.name })}</span>
                        )}
                    </p>
                )}
                {post.featured_media && (
                    <figure className="mt-6">
                        <img
                            src={mediaUrl(post.featured_media)}
                            alt={post.featured_media.alt ?? ''}
                            width={post.featured_media.width ?? undefined}
                            height={post.featured_media.height ?? undefined}
                            className="w-full rounded-lg"
                        />
                        {post.featured_media.caption && (
                            <figcaption className="mt-2 text-center text-sm text-site-muted">
                                {post.featured_media.caption}
                            </figcaption>
                        )}
                    </figure>
                )}
            </header>

            <BlockRenderer blocks={post.blocks} interactive={!preview} />

            {!isPage && post.tags && post.tags.length > 0 && (
                <footer className="mt-10 flex flex-wrap items-center gap-2 border-t border-site-border pt-6 text-sm">
                    <span className="text-site-muted">{t('site.tagged')}</span>
                    {post.tags.map((tag) => (
                        <Link
                            key={tag.id}
                            href={`/tag/${tag.slug}`}
                            className="rounded-full border border-site-border px-3 py-1 hover:border-accent hover:text-accent"
                        >
                            {tag.name}
                        </Link>
                    ))}
                </footer>
            )}

            {site.show_author && !isPage && post.author?.bio && (
                <aside className="mt-8 rounded-lg border border-site-border bg-site-surface p-5">
                    <p className="text-xs font-semibold tracking-wide text-site-muted uppercase">
                        {t('site.about_author')}
                    </p>
                    <p className="mt-1 font-semibold">{post.author.name}</p>
                    <p className="mt-1 text-sm text-site-muted">{post.author.bio}</p>
                </aside>
            )}

            {showDiscussion ? (
                <section
                    id="comments"
                    aria-labelledby="comments-heading"
                    className="mt-12 border-t border-site-border pt-8"
                >
                    <h2 id="comments-heading" className="text-2xl font-semibold">
                        {comments.length === 0
                            ? t('site.comments')
                            : t('site.comment_count', { count: comments.length })}
                    </h2>

                    {topLevel.length > 0 && (
                        <ul className="mt-6 flex flex-col gap-4">
                            {topLevel.map((comment) => (
                                <CommentItem
                                    key={comment.id}
                                    comment={comment}
                                    replies={repliesOf(comment)}
                                    post={post}
                                    canComment={can_comment && !preview}
                                />
                            ))}
                        </ul>
                    )}

                    <div className="mt-8">
                        {preview ? null : can_comment ? (
                            <>
                                <h3 className="mb-3 text-lg font-semibold">{t('site.leave_comment')}</h3>
                                {site.comment_moderation && !auth.user && (
                                    <p className="mb-3 text-sm text-site-muted">{t('site.moderation_notice')}</p>
                                )}
                                <CommentForm post={post} parentId={null} />
                            </>
                        ) : comments_open ? (
                            <p className="text-sm text-site-muted">
                                {rich('site.sign_in_to_comment', {
                                    link: (chunk) => (
                                        <Link href="/login" className="text-accent underline">
                                            {chunk}
                                        </Link>
                                    ),
                                })}
                            </p>
                        ) : comments_closed_notice ? (
                            <p className="text-sm text-site-muted">{t('site.comments_closed')}</p>
                        ) : null}
                    </div>
                </section>
            ) : (
                comments_closed_notice && (
                    <p id="comments" className="mt-12 border-t border-site-border pt-8 text-sm text-site-muted">
                        {t('site.comments_closed')}
                    </p>
                )
            )}
        </article>
    );
}

PostPage.layout = (page: React.ReactNode) => <SiteLayout>{page}</SiteLayout>;
