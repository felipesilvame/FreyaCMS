import { Link, router, useForm } from '@inertiajs/react';
import { useState } from 'react';
import BlockEditor from '@/components/BlockEditor';
import { MediaPicker } from '@/components/MediaLibrary';
import { Badge, Button, Card, Checkbox, Field, Input, Select, Textarea } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { formatDate, fromLocalInput, mediaUrl, slugify, toLocalInput } from '@/lib/utils';
import type { Block, Category, Media, Post, PostKind, RequestedStatus, Tag } from '@/types';

interface Props {
    post: Post | null;
    kind: PostKind;
    categories: Category[];
    tags: Tag[];
    can: { publish: boolean; delete: boolean };
    revisions_count: number;
}

interface FormData {
    title: string;
    slug: string;
    excerpt: string;
    blocks: Block[];
    meta_title: string;
    meta_description: string;
    comments_enabled: boolean;
    featured_media_id: number | null;
    status: RequestedStatus;
    published_at: string;
    category_ids: number[];
    tags: string;
    menu_order: number;
}

function initialStatus(post: Post | null, canPublish: boolean): RequestedStatus {
    if (!post || post.status === 'trash') return 'draft';
    if (post.status === 'pending') return canPublish ? 'draft' : 'pending';
    return post.status;
}

export default function Edit({ post, kind, categories, tags, can, revisions_count }: Props) {
    const base = kind === 'page' ? '/admin/pages' : '/admin/posts';
    const noun = kind === 'page' ? 'page' : 'post';
    const [featured, setFeatured] = useState<Media | null>(post?.featured_media ?? null);
    const [picking, setPicking] = useState(false);
    const [slugTouched, setSlugTouched] = useState(Boolean(post));

    const form = useForm<FormData>({
        title: post?.title ?? '',
        slug: post?.slug ?? '',
        excerpt: post?.excerpt ?? '',
        blocks: post?.blocks ?? [{ type: 'paragraph', id: 'intro', html: '' }],
        meta_title: post?.meta_title ?? '',
        meta_description: post?.meta_description ?? '',
        comments_enabled: post?.comments_enabled ?? true,
        featured_media_id: post?.featured_media_id ?? null,
        status: initialStatus(post, can.publish),
        published_at: toLocalInput(post?.published_at),
        category_ids: post?.categories?.map((category) => category.id) ?? [],
        tags: post?.tags?.map((tag) => tag.name).join(', ') ?? '',
        menu_order: post?.menu_order ?? 0,
    });

    const { data, setData, errors, processing } = form;

    const submit = (event: React.FormEvent) => {
        event.preventDefault();

        form.transform((values) => ({
            ...values,
            slug: values.slug || null,
            excerpt: values.excerpt || null,
            meta_title: values.meta_title || null,
            meta_description: values.meta_description || null,
            published_at:
                values.status === 'scheduled' || values.status === 'published'
                    ? fromLocalInput(values.published_at)
                    : null,
            tags: values.tags
                .split(',')
                .map((tag) => tag.trim())
                .filter(Boolean),
        }));

        if (post) {
            form.put(`${base}/${post.id}`, { preserveScroll: true });
        } else {
            form.post(base);
        }
    };

    const trash = () => post && router.post(`/admin/posts/${post.id}/trash`);
    const restore = () => post && router.delete(`/admin/posts/${post.id}/trash`);
    const destroy = () => {
        if (post && window.confirm(`Permanently delete this ${noun}? This cannot be undone.`)) {
            router.delete(`${base}/${post.id}`);
        }
    };

    const blockErrors = Object.entries(errors)
        .filter(([key]) => key.startsWith('blocks'))
        .map(([, message]) => message);

    const statusOptions: { value: RequestedStatus; label: string }[] = can.publish
        ? [
              { value: 'draft', label: 'Draft' },
              { value: 'published', label: 'Published' },
              { value: 'scheduled', label: 'Scheduled' },
          ]
        : [
              { value: 'draft', label: 'Draft' },
              { value: 'pending', label: 'Submit for review' },
          ];

    const saveLabel = () => {
        if (processing) return 'Saving…';
        if (data.status === 'published') return post?.status === 'published' ? 'Update' : 'Publish';
        if (data.status === 'scheduled') return 'Schedule';
        if (data.status === 'pending') return 'Submit for review';
        return 'Save draft';
    };

    return (
        <form onSubmit={submit} className="grid gap-6 lg:grid-cols-[minmax(0,1fr)_300px]">
            <div className="flex flex-col gap-5">
                <div className="flex items-center justify-between gap-3">
                    <Link href={base} className="text-sm text-slate-500 hover:text-slate-900">
                        ← Back to {noun}s
                    </Link>
                    {post && (
                        <div className="flex items-center gap-2 text-xs text-slate-500">
                            <Badge value={post.status} />
                            <span>Last saved {formatDate(post.updated_at, true)}</span>
                        </div>
                    )}
                </div>

                <Field error={errors.title}>
                    <Input
                        value={data.title}
                        onChange={(event) => {
                            setData('title', event.target.value);
                            if (!slugTouched) setData('slug', slugify(event.target.value));
                        }}
                        placeholder={`Add ${noun} title`}
                        className="border-0 bg-transparent px-0 text-3xl font-semibold shadow-none focus:ring-0"
                        required
                    />
                </Field>

                <Field
                    label="Permalink"
                    error={errors.slug}
                    hint={`${kind === 'page' ? '/' : '/blog/'}${data.slug || '…'}`}
                >
                    <Input
                        value={data.slug}
                        onChange={(event) => {
                            setSlugTouched(true);
                            setData('slug', event.target.value);
                        }}
                        placeholder="Generated from the title"
                    />
                </Field>

                <div>
                    <h2 className="mb-2 text-sm font-medium text-slate-700">Content</h2>
                    <BlockEditor blocks={data.blocks} onChange={(blocks) => setData('blocks', blocks)} />
                    {blockErrors.length > 0 && (
                        <ul className="mt-2 text-xs text-red-600">
                            {blockErrors.map((message, index) => (
                                <li key={index}>{message}</li>
                            ))}
                        </ul>
                    )}
                </div>

                <Card title="Excerpt">
                    <Field
                        hint="Shown in listings and feeds. Generated from the content when left empty."
                        error={errors.excerpt}
                    >
                        <Textarea
                            value={data.excerpt}
                            onChange={(event) => setData('excerpt', event.target.value)}
                            rows={3}
                        />
                    </Field>
                </Card>

                <Card title="Search engine optimization">
                    <div className="flex flex-col gap-4">
                        <Field
                            label="Meta title"
                            hint={`${data.meta_title.length}/255 · falls back to the ${noun} title`}
                            error={errors.meta_title}
                        >
                            <Input
                                value={data.meta_title}
                                onChange={(event) => setData('meta_title', event.target.value)}
                                maxLength={255}
                            />
                        </Field>
                        <Field
                            label="Meta description"
                            hint={`${data.meta_description.length}/320 · falls back to the excerpt`}
                            error={errors.meta_description}
                        >
                            <Textarea
                                value={data.meta_description}
                                onChange={(event) => setData('meta_description', event.target.value)}
                                rows={2}
                                maxLength={320}
                            />
                        </Field>
                    </div>
                </Card>
            </div>

            <aside className="flex flex-col gap-4">
                <Card title="Publish">
                    <div className="flex flex-col gap-4">
                        <Field label="Status" error={errors.status}>
                            <Select
                                value={data.status}
                                onChange={(event) => setData('status', event.target.value as RequestedStatus)}
                            >
                                {statusOptions.map((option) => (
                                    <option key={option.value} value={option.value}>
                                        {option.label}
                                    </option>
                                ))}
                            </Select>
                        </Field>

                        {(data.status === 'scheduled' || data.status === 'published') && (
                            <Field
                                label={data.status === 'scheduled' ? 'Publish on' : 'Publish date'}
                                error={errors.published_at}
                                hint={data.status === 'published' ? 'Leave empty to publish now.' : undefined}
                            >
                                <Input
                                    type="datetime-local"
                                    value={data.published_at}
                                    onChange={(event) => setData('published_at', event.target.value)}
                                    required={data.status === 'scheduled'}
                                />
                            </Field>
                        )}

                        {post?.status === 'trash' && (
                            <p className="rounded-md bg-red-50 px-3 py-2 text-xs text-red-700">
                                This {noun} is in the trash. Saving restores it with the status chosen above.
                            </p>
                        )}

                        <div className="flex flex-col gap-2">
                            <Button type="submit" disabled={processing}>
                                {saveLabel()}
                            </Button>
                            {post && (
                                <a
                                    href={`/admin/posts/${post.id}/preview`}
                                    target="_blank"
                                    rel="noreferrer"
                                    className="text-center text-sm text-slate-600 underline"
                                >
                                    Preview changes ↗
                                </a>
                            )}
                        </div>

                        {post && (
                            <div className="flex flex-col gap-1 border-t border-slate-100 pt-3 text-sm">
                                <Link
                                    href={`/admin/posts/${post.id}/revisions`}
                                    className="text-slate-600 hover:text-slate-900"
                                >
                                    Revisions ({revisions_count})
                                </Link>
                                {can.delete && post.status !== 'trash' && (
                                    <button
                                        type="button"
                                        onClick={trash}
                                        className="text-left text-red-600 hover:underline"
                                    >
                                        Move to trash
                                    </button>
                                )}
                                {can.delete && post.status === 'trash' && (
                                    <>
                                        <button
                                            type="button"
                                            onClick={restore}
                                            className="text-left text-slate-600 hover:underline"
                                        >
                                            Restore from trash
                                        </button>
                                        <button
                                            type="button"
                                            onClick={destroy}
                                            className="text-left text-red-600 hover:underline"
                                        >
                                            Delete permanently
                                        </button>
                                    </>
                                )}
                            </div>
                        )}
                    </div>
                </Card>

                <Card title="Featured image">
                    <div className="flex flex-col gap-2">
                        {featured ? (
                            <img
                                src={mediaUrl(featured)}
                                alt={featured.alt ?? ''}
                                className="aspect-video w-full rounded-md object-cover"
                            />
                        ) : (
                            <p className="text-xs text-slate-500">No featured image.</p>
                        )}
                        <div className="flex gap-2">
                            <Button variant="secondary" onClick={() => setPicking(true)}>
                                {featured ? 'Replace' : 'Choose image'}
                            </Button>
                            {featured && (
                                <Button
                                    variant="ghost"
                                    onClick={() => {
                                        setFeatured(null);
                                        setData('featured_media_id', null);
                                    }}
                                >
                                    Remove
                                </Button>
                            )}
                        </div>
                        {errors.featured_media_id && <p className="text-xs text-red-600">{errors.featured_media_id}</p>}
                    </div>
                </Card>

                {kind === 'post' && (
                    <>
                        <Card title="Categories">
                            {categories.length === 0 ? (
                                <p className="text-xs text-slate-500">
                                    No categories yet.{' '}
                                    <Link href="/admin/categories" className="underline">
                                        Create one
                                    </Link>
                                    .
                                </p>
                            ) : (
                                <div className="flex flex-col gap-2">
                                    {categories.map((category) => (
                                        <Checkbox
                                            key={category.id}
                                            label={category.name}
                                            checked={data.category_ids.includes(category.id)}
                                            onChange={(event) =>
                                                setData(
                                                    'category_ids',
                                                    event.target.checked
                                                        ? [...data.category_ids, category.id]
                                                        : data.category_ids.filter((id) => id !== category.id),
                                                )
                                            }
                                        />
                                    ))}
                                </div>
                            )}
                            {errors.category_ids && <p className="mt-2 text-xs text-red-600">{errors.category_ids}</p>}
                        </Card>

                        <Card title="Tags">
                            <Field
                                hint="Separate tags with commas. New tags are created automatically."
                                error={errors.tags}
                            >
                                <Input
                                    value={data.tags}
                                    onChange={(event) => setData('tags', event.target.value)}
                                    list="known-tags"
                                    placeholder="rust, laravel"
                                />
                            </Field>
                            <datalist id="known-tags">
                                {tags.map((tag) => (
                                    <option key={tag.id} value={tag.name} />
                                ))}
                            </datalist>
                        </Card>
                    </>
                )}

                {kind === 'page' && (
                    <Card title="Page attributes">
                        <Field
                            label="Menu order"
                            hint="Lower numbers come first in menus and lists."
                            error={errors.menu_order}
                        >
                            <Input
                                type="number"
                                value={data.menu_order}
                                onChange={(event) => setData('menu_order', Number(event.target.value))}
                            />
                        </Field>
                    </Card>
                )}

                <Card title="Discussion">
                    <Checkbox
                        label="Allow comments"
                        description="Only applies when comments are enabled in the site settings."
                        checked={data.comments_enabled}
                        onChange={(event) => setData('comments_enabled', event.target.checked)}
                    />
                </Card>
            </aside>

            {picking && (
                <MediaPicker
                    kind="image"
                    onPick={(media) => {
                        setFeatured(media);
                        setData('featured_media_id', media.id);
                        setPicking(false);
                    }}
                    onClose={() => setPicking(false)}
                />
            )}
        </form>
    );
}

Edit.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
