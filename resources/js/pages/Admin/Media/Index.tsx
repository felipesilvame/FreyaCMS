import { Form, router } from '@inertiajs/react';
import { useState } from 'react';
import { ImageEditor } from '@/components/ImageEditor';
import { KindSelect, MediaGrid, MediaThumb, Uploader } from '@/components/MediaLibrary';
import Pagination from '@/components/Pagination';
import { Button, EmptyState, Field, Input, Modal, PageHeader, Textarea } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { useI18n } from '@/i18n';
import { formatBytes, mediaUrl } from '@/lib/utils';
import type { Media, Paginated } from '@/types';

interface Props {
    media: Paginated<Media>;
    filters: { kind: string | null; q: string };
    can_upload: boolean;
}

export default function Index({ media, filters, can_upload }: Props) {
    const { t, formatDate } = useI18n();
    const [selected, setSelected] = useState<Media | null>(null);
    const [editing, setEditing] = useState(false);
    const [query, setQuery] = useState(filters.q);

    const visit = (kind: string | null, q: string) => {
        const params: Record<string, string> = {};
        if (kind) params.kind = kind;
        if (q) params.q = q;
        router.get('/admin/media', params, { preserveState: true, replace: true });
    };

    const refresh = () => router.reload({ only: ['media'] });

    const close = () => {
        setSelected(null);
        setEditing(false);
    };

    const destroy = (item: Media) => {
        if (window.confirm(t('media.confirm_delete', { name: item.file_name }))) {
            router.delete(`/admin/media/${item.id}`, { onSuccess: close });
        }
    };

    return (
        <>
            <PageHeader title={t('media.title')} description={t('media.intro')} />

            {can_upload && (
                <div className="mb-6">
                    <Uploader onUploaded={refresh} />
                </div>
            )}

            <div className="mb-4 flex flex-wrap items-center gap-2">
                <KindSelect value={filters.kind ?? ''} onChange={(kind) => visit(kind || null, query)} />
                <form
                    onSubmit={(event) => {
                        event.preventDefault();
                        visit(filters.kind, query);
                    }}
                    className="flex gap-2"
                >
                    <Input
                        type="search"
                        placeholder={t('media.search')}
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        className="w-56"
                    />
                    <Button variant="secondary" type="submit">
                        {t('common.search')}
                    </Button>
                </form>
                <p className="ml-auto text-sm text-slate-500">{t('media.count', { count: media.total })}</p>
            </div>

            {media.data.length === 0 ? (
                <EmptyState title={t('media.empty')} />
            ) : (
                <MediaGrid items={media.data} selectedId={selected?.id} onSelect={setSelected} />
            )}

            <Pagination paginator={media} className="mt-4" />

            {selected && (
                <Modal title={selected.title ?? selected.file_name} onClose={close} wide>
                    {editing ? (
                        <ImageEditor
                            media={selected}
                            onCancel={() => setEditing(false)}
                            onSaved={(updated) => {
                                setSelected(updated);
                                setEditing(false);
                                refresh();
                            }}
                        />
                    ) : (
                        <div className="grid gap-6 md:grid-cols-2">
                            <div className="flex flex-col gap-4">
                                <div className="aspect-video overflow-hidden rounded-md bg-slate-100">
                                    {selected.kind === 'video' ? (
                                        <video src={mediaUrl(selected)} controls className="h-full w-full" />
                                    ) : selected.kind === 'audio' ? (
                                        <div className="flex h-full items-center justify-center p-4">
                                            <audio src={mediaUrl(selected)} controls className="w-full" />
                                        </div>
                                    ) : (
                                        <MediaThumb media={selected} className="object-contain" />
                                    )}
                                </div>
                                <dl className="grid grid-cols-2 gap-x-4 gap-y-1 text-xs text-slate-600">
                                    <dt className="font-medium">{t('media.file')}</dt>
                                    <dd className="truncate">{selected.file_name}</dd>
                                    <dt className="font-medium">{t('media.type')}</dt>
                                    <dd>{selected.mime_type}</dd>
                                    <dt className="font-medium">{t('media.size')}</dt>
                                    <dd>{formatBytes(selected.size)}</dd>
                                    {selected.width && (
                                        <>
                                            <dt className="font-medium">{t('media.dimensions')}</dt>
                                            <dd>
                                                {selected.width} × {selected.height}
                                            </dd>
                                        </>
                                    )}
                                    <dt className="font-medium">{t('media.uploaded')}</dt>
                                    <dd>
                                        {selected.user
                                            ? t('media.uploaded_by', {
                                                  date: formatDate(selected.created_at, true),
                                                  name: selected.user.name,
                                              })
                                            : formatDate(selected.created_at, true)}
                                    </dd>
                                    <dt className="font-medium">{t('media.url')}</dt>
                                    <dd>
                                        <a
                                            href={mediaUrl(selected)}
                                            target="_blank"
                                            rel="noreferrer"
                                            className="break-all underline"
                                        >
                                            {mediaUrl(selected)}
                                        </a>
                                    </dd>
                                </dl>
                                {selected.kind === 'image' && (
                                    <Button variant="secondary" className="self-start" onClick={() => setEditing(true)}>
                                        {t('media.edit_image')}
                                    </Button>
                                )}
                            </div>

                            <div className="flex flex-col gap-4">
                                <Form
                                    action={`/admin/media/${selected.id}`}
                                    method="put"
                                    options={{ preserveScroll: true }}
                                    className="flex flex-col gap-3"
                                    key={selected.id}
                                >
                                    {({ errors, processing }) => (
                                        <>
                                            <Field label={t('common.title')} error={errors.title}>
                                                <Input name="title" defaultValue={selected.title ?? ''} />
                                            </Field>
                                            <Field
                                                label={t('common.alt_text')}
                                                hint={t('media.alt_hint')}
                                                error={errors.alt}
                                            >
                                                <Input name="alt" defaultValue={selected.alt ?? ''} />
                                            </Field>
                                            <Field label={t('common.caption')} error={errors.caption}>
                                                <Textarea
                                                    name="caption"
                                                    defaultValue={selected.caption ?? ''}
                                                    rows={3}
                                                />
                                            </Field>
                                            <div className="flex items-center justify-between">
                                                <Button type="submit" disabled={processing}>
                                                    {t('media.save_details')}
                                                </Button>
                                                <Button variant="danger" onClick={() => destroy(selected)}>
                                                    {t('media.delete_file')}
                                                </Button>
                                            </div>
                                        </>
                                    )}
                                </Form>
                            </div>
                        </div>
                    )}
                </Modal>
            )}
        </>
    );
}

Index.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
