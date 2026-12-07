import { Form, router } from '@inertiajs/react';
import { useState } from 'react';
import { Button, Card, EmptyState, Field, Input, PageHeader } from '@/components/ui';
import { useI18n } from '@/i18n';
import AdminLayout from '@/layouts/AdminLayout';
import type { Tag } from '@/types';

interface Props {
    tags: Tag[];
    can_manage: boolean;
    can_create: boolean;
}

function TagForm({ tag, onDone }: { tag?: Tag; onDone?: () => void }) {
    const { t } = useI18n();

    return (
        <Form
            action={tag ? `/admin/tags/${tag.slug}` : '/admin/tags'}
            method={tag ? 'put' : 'post'}
            resetOnSuccess={!tag}
            onSuccess={onDone}
            className="flex flex-col gap-3"
        >
            {({ errors, processing }) => (
                <>
                    <Field label={t('common.name')} error={errors.name}>
                        <Input name="name" defaultValue={tag?.name ?? ''} required />
                    </Field>
                    <Field label={t('common.slug')} hint={t('common.slug_hint')} error={errors.slug}>
                        <Input name="slug" defaultValue={tag?.slug ?? ''} />
                    </Field>
                    <div className="flex gap-2">
                        <Button type="submit" disabled={processing}>
                            {tag ? t('common.save') : t('tags.add')}
                        </Button>
                        {onDone && (
                            <Button variant="ghost" onClick={onDone}>
                                {t('common.cancel')}
                            </Button>
                        )}
                    </div>
                </>
            )}
        </Form>
    );
}

export default function Index({ tags, can_manage, can_create }: Props) {
    const { t } = useI18n();
    const [editing, setEditing] = useState<number | null>(null);

    const destroy = (tag: Tag) => {
        if (window.confirm(t('tags.confirm_delete', { name: tag.name }))) {
            router.delete(`/admin/tags/${tag.slug}`);
        }
    };

    return (
        <>
            <PageHeader title={t('common.tags')} description={t('tags.intro')} />

            <div className="grid gap-6 lg:grid-cols-[320px_minmax(0,1fr)]">
                {can_create && (
                    <Card title={t('tags.add_title')}>
                        <TagForm />
                    </Card>
                )}

                <div>
                    {tags.length === 0 ? (
                        <EmptyState title={t('tags.empty')} />
                    ) : (
                        <ul className="flex flex-wrap gap-2">
                            {tags.map((tag) =>
                                editing === tag.id ? (
                                    <li
                                        key={tag.id}
                                        className="w-full rounded-lg border border-slate-200 bg-white p-4 shadow-sm"
                                    >
                                        <TagForm tag={tag} onDone={() => setEditing(null)} />
                                    </li>
                                ) : (
                                    <li
                                        key={tag.id}
                                        className="flex items-center gap-2 rounded-full border border-slate-200 bg-white py-1 pr-2 pl-3 text-sm shadow-sm"
                                    >
                                        <a
                                            href={`/tag/${tag.slug}`}
                                            target="_blank"
                                            rel="noreferrer"
                                            className="font-medium text-slate-800 hover:underline"
                                        >
                                            {tag.name}
                                        </a>
                                        {can_manage && (
                                            <>
                                                <button
                                                    type="button"
                                                    onClick={() => setEditing(tag.id)}
                                                    className="text-xs text-slate-500 hover:text-slate-900"
                                                >
                                                    {t('common.edit')}
                                                </button>
                                                <button
                                                    type="button"
                                                    onClick={() => destroy(tag)}
                                                    className="text-xs text-red-600"
                                                    aria-label={t('tags.delete_label', { name: tag.name })}
                                                >
                                                    ✕
                                                </button>
                                            </>
                                        )}
                                    </li>
                                ),
                            )}
                        </ul>
                    )}
                </div>
            </div>
        </>
    );
}

Index.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
