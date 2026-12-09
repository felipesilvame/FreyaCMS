import { Link, router, useForm } from '@inertiajs/react';
import { useState } from 'react';
import BlockEditor from '@/components/BlockEditor';
import { MediaPicker } from '@/components/MediaLibrary';
import Icon from '@/components/Icon';
import { Badge, Button, Card, Checkbox, Field, Input, Select, Textarea } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { useI18n } from '@/i18n';
import { fromLocalInput, mediaUrl, slugify, toLocalInput } from '@/lib/utils';
import type {
    Block,
    Category,
    ContentWidth,
    Media,
    PageLayout,
    PluginBlockType,
    Post,
    PostKind,
    RequestedStatus,
    Tag,
    TemplateChoice,
} from '@/types';

interface Props {
    post: Post | null;
    kind: PostKind;
    categories: Category[];
    tags: Tag[];
    can: { publish: boolean; delete: boolean };
    revisions_count: number;
    plugin_blocks: PluginBlockType[];
    templates: TemplateChoice[];
}

interface FormData extends PageLayout {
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
    is_template: boolean;
    template_id: number | null;
}

function initialStatus(post: Post | null, canPublish: boolean): RequestedStatus {
    if (!post || post.status === 'trash') return 'draft';
    if (post.status === 'pending') return canPublish ? 'draft' : 'pending';
    return post.status;
}

export default function Edit({ post, kind, categories, tags, can, revisions_count, plugin_blocks, templates }: Props) {
    const base = kind === 'page' ? '/admin/pages' : '/admin/posts';
    const { t, rich, formatDate } = useI18n();
    const [featured, setFeatured] = useState<Media | null>(post?.featured_media ?? null);
    const [picking, setPicking] = useState(false);
    const [slugTouched, setSlugTouched] = useState(Boolean(post));
    const [inspector, setInspector] = useState<HTMLElement | null>(null);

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
        show_header: post?.show_header ?? true,
        show_navigation: post?.show_navigation ?? true,
        show_footer: post?.show_footer ?? true,
        show_title: post?.show_title ?? true,
        content_width: post?.content_width ?? 'normal',
        is_template: post?.is_template ?? false,
        template_id: post?.template_id ?? null,
    });

    const { data, setData, errors, processing } = form;

    // A page can't inherit from itself, and a template inherits from nothing.
    const choices = templates.filter((template) => template.id !== post?.id);
    const inherited = data.is_template ? undefined : choices.find((template) => template.id === data.template_id);

    const submit = (event: React.FormEvent) => {
        event.preventDefault();

        form.transform((values) => ({
            ...values,
            template_id: inherited?.id ?? null,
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
        if (post && window.confirm(t(`posts.${kind}.confirm_delete`))) {
            router.delete(`${base}/${post.id}`);
        }
    };

    const blockErrors = Object.entries(errors)
        .filter(([key]) => key.startsWith('blocks'))
        .map(([, message]) => message);

    const statusOptions: { value: RequestedStatus; label: string }[] = can.publish
        ? [
              { value: 'draft', label: t('status.draft') },
              { value: 'published', label: t('status.published') },
              { value: 'scheduled', label: t('status.scheduled') },
          ]
        : [
              { value: 'draft', label: t('status.draft') },
              { value: 'pending', label: t('posts.submit_for_review') },
          ];

    const saveLabel = () => {
        if (processing) return t('common.saving');
        if (data.status === 'published') return post?.status === 'published' ? t('posts.update') : t('posts.publish');
        if (data.status === 'scheduled') return t('posts.schedule');
        if (data.status === 'pending') return t('posts.submit_for_review');
        return t('posts.save_draft');
    };

    return (
        <form onSubmit={submit} className="grid gap-6 lg:grid-cols-[minmax(0,1fr)_300px]">
            <div className="flex flex-col gap-5">
                <div className="flex items-center justify-between gap-3">
                    <Link
                        href={base}
                        className="inline-flex items-center gap-1.5 text-sm text-slate-500 hover:text-slate-900"
                    >
                        <Icon name="back" className="size-4" />
                        {t(`posts.${kind}.back`)}
                    </Link>
                    {post && (
                        <div className="flex items-center gap-2 text-xs text-slate-500">
                            <Badge value={post.status} />
                            <span>{t('posts.last_saved', { date: formatDate(post.updated_at, true) })}</span>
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
                        placeholder={t(`posts.${kind}.title_placeholder`)}
                        className="border-0 bg-transparent px-0 text-3xl font-semibold shadow-none focus:ring-0"
                        required
                    />
                </Field>

                <Field
                    label={t('posts.permalink')}
                    error={errors.slug}
                    hint={`${kind === 'page' ? '/' : '/blog/'}${data.slug || '…'}`}
                >
                    <Input
                        value={data.slug}
                        onChange={(event) => {
                            setSlugTouched(true);
                            setData('slug', event.target.value);
                        }}
                        placeholder={t('posts.permalink_placeholder')}
                    />
                </Field>

                <div>
                    <h2 className="mb-2 text-sm font-medium text-slate-700">{t('posts.content')}</h2>
                    <BlockEditor
                        pluginBlocks={plugin_blocks}
                        blocks={data.blocks}
                        onChange={(blocks) => setData('blocks', blocks)}
                        layout={inherited ?? data}
                        title={data.title}
                        template={data.is_template}
                        inspector={inspector}
                    />
                    {blockErrors.length > 0 && (
                        <ul className="mt-2 text-xs text-red-600">
                            {blockErrors.map((message, index) => (
                                <li key={index}>{message}</li>
                            ))}
                        </ul>
                    )}
                </div>

                <Card title={t('posts.excerpt')}>
                    <Field hint={t('posts.excerpt_hint')} error={errors.excerpt}>
                        <Textarea
                            value={data.excerpt}
                            onChange={(event) => setData('excerpt', event.target.value)}
                            rows={3}
                        />
                    </Field>
                </Card>

                <Card title={t('posts.seo')}>
                    <div className="flex flex-col gap-4">
                        <Field
                            label={t('posts.meta_title')}
                            hint={t(`posts.${kind}.meta_title_hint`, { count: data.meta_title.length })}
                            error={errors.meta_title}
                        >
                            <Input
                                value={data.meta_title}
                                onChange={(event) => setData('meta_title', event.target.value)}
                                maxLength={255}
                            />
                        </Field>
                        <Field
                            label={t('posts.meta_description')}
                            hint={t('posts.meta_description_hint', { count: data.meta_description.length })}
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
                <div ref={setInspector} />

                <Card title={t('posts.publish_card')}>
                    <div className="flex flex-col gap-4">
                        <Field label={t('common.status')} error={errors.status}>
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
                                label={data.status === 'scheduled' ? t('posts.publish_on') : t('posts.publish_date')}
                                error={errors.published_at}
                                hint={data.status === 'published' ? t('posts.publish_now_hint') : undefined}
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
                                {t(`posts.${kind}.in_trash`)}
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
                                    {t('posts.preview_changes')} ↗
                                </a>
                            )}
                        </div>

                        {post && (
                            <div className="flex flex-col gap-1 border-t border-slate-100 pt-3 text-sm">
                                <Link
                                    href={`/admin/posts/${post.id}/revisions`}
                                    className="text-slate-600 hover:text-slate-900"
                                >
                                    {t('posts.revisions_link', { count: revisions_count })}
                                </Link>
                                {can.delete && post.status !== 'trash' && (
                                    <button
                                        type="button"
                                        onClick={trash}
                                        className="text-left text-red-600 hover:underline"
                                    >
                                        {t('posts.move_to_trash')}
                                    </button>
                                )}
                                {can.delete && post.status === 'trash' && (
                                    <>
                                        <button
                                            type="button"
                                            onClick={restore}
                                            className="text-left text-slate-600 hover:underline"
                                        >
                                            {t('posts.restore_from_trash')}
                                        </button>
                                        <button
                                            type="button"
                                            onClick={destroy}
                                            className="text-left text-red-600 hover:underline"
                                        >
                                            {t('common.delete_permanently')}
                                        </button>
                                    </>
                                )}
                            </div>
                        )}
                    </div>
                </Card>

                <Card title={t('posts.featured_image')}>
                    <div className="flex flex-col gap-2">
                        {featured ? (
                            <img
                                src={mediaUrl(featured)}
                                alt={featured.alt ?? ''}
                                className="aspect-video w-full rounded-md object-cover"
                            />
                        ) : (
                            <p className="text-xs text-slate-500">{t('posts.no_featured_image')}</p>
                        )}
                        <div className="flex gap-2">
                            <Button variant="secondary" onClick={() => setPicking(true)}>
                                {featured ? t('common.replace') : t('common.choose_image')}
                            </Button>
                            {featured && (
                                <Button
                                    variant="ghost"
                                    onClick={() => {
                                        setFeatured(null);
                                        setData('featured_media_id', null);
                                    }}
                                >
                                    {t('common.remove')}
                                </Button>
                            )}
                        </div>
                        {errors.featured_media_id && <p className="text-xs text-red-600">{errors.featured_media_id}</p>}
                    </div>
                </Card>

                {kind === 'post' && (
                    <>
                        <Card title={t('common.categories')}>
                            {categories.length === 0 ? (
                                <p className="text-xs text-slate-500">
                                    {rich('posts.no_categories', {
                                        link: (chunk) => (
                                            <Link href="/admin/categories" className="underline">
                                                {chunk}
                                            </Link>
                                        ),
                                    })}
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

                        <Card title={t('common.tags')}>
                            <Field hint={t('posts.tags_hint')} error={errors.tags}>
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

                {(kind === 'page' || choices.length > 0) && (
                    <Card title={t('posts.template.title')}>
                        <div className="flex flex-col gap-3">
                            {kind === 'page' && (
                                <Checkbox
                                    label={t('posts.template.is_template')}
                                    description={t('posts.template.is_template_hint')}
                                    checked={data.is_template}
                                    onChange={(event) => setData('is_template', event.target.checked)}
                                />
                            )}
                            {!data.is_template &&
                                (choices.length > 0 ? (
                                    <Field
                                        label={t('posts.template.inherit')}
                                        hint={t('posts.template.inherit_hint')}
                                        error={errors.template_id}
                                    >
                                        <Select
                                            value={inherited?.id ?? ''}
                                            onChange={(event) =>
                                                setData('template_id', Number(event.target.value) || null)
                                            }
                                        >
                                            <option value="">{t('posts.template.none')}</option>
                                            {choices.map((template) => (
                                                <option key={template.id} value={template.id}>
                                                    {template.title}
                                                </option>
                                            ))}
                                        </Select>
                                    </Field>
                                ) : (
                                    <p className="text-xs text-slate-500">{t('posts.template.no_templates')}</p>
                                ))}
                        </div>
                    </Card>
                )}

                {kind === 'page' && inherited && (
                    <Card title={t('posts.layout.title')}>
                        <p className="text-xs text-slate-500">
                            {t('posts.template.layout_inherited', { title: inherited.title })}
                        </p>
                    </Card>
                )}

                {kind === 'page' && !inherited && (
                    <Card title={t('posts.layout.title')}>
                        <div className="flex flex-col gap-3">
                            <Checkbox
                                label={t('posts.layout.show_header')}
                                checked={data.show_header}
                                onChange={(event) => setData('show_header', event.target.checked)}
                            />
                            <Checkbox
                                label={t('posts.layout.show_navigation')}
                                checked={data.show_navigation}
                                onChange={(event) => setData('show_navigation', event.target.checked)}
                            />
                            <Checkbox
                                label={t('posts.layout.show_footer')}
                                checked={data.show_footer}
                                onChange={(event) => setData('show_footer', event.target.checked)}
                            />
                            <Checkbox
                                label={t('posts.layout.show_title')}
                                description={t('posts.layout.show_title_hint')}
                                checked={data.show_title}
                                onChange={(event) => setData('show_title', event.target.checked)}
                            />
                            <Field label={t('posts.layout.content_width')} error={errors.content_width}>
                                <Select
                                    value={data.content_width}
                                    onChange={(event) => setData('content_width', event.target.value as ContentWidth)}
                                >
                                    <option value="normal">{t('posts.layout.widths.normal')}</option>
                                    <option value="wide">{t('posts.layout.widths.wide')}</option>
                                    <option value="full">{t('posts.layout.widths.full')}</option>
                                </Select>
                            </Field>
                        </div>
                    </Card>
                )}

                {kind === 'page' && (
                    <Card title={t('posts.page_attributes')}>
                        <Field
                            label={t('posts.menu_order')}
                            hint={t('posts.menu_order_hint')}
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

                <Card title={t('posts.discussion')}>
                    <Checkbox
                        label={t('posts.allow_comments')}
                        description={t('posts.allow_comments_hint')}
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
