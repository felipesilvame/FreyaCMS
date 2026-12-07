import { Form, router } from '@inertiajs/react';
import { useState } from 'react';
import { Button, Card, EmptyState, Field, Input, PageHeader, Select, Textarea } from '@/components/ui';
import { useI18n } from '@/i18n';
import AdminLayout from '@/layouts/AdminLayout';
import type { Category } from '@/types';

interface Props {
    categories: Category[];
    can_manage: boolean;
}

function CategoryForm({
    category,
    categories,
    onDone,
}: {
    category?: Category;
    categories: Category[];
    onDone?: () => void;
}) {
    const { t } = useI18n();
    const parents = categories.filter((item) => item.id !== category?.id);

    return (
        <Form
            action={category ? `/admin/categories/${category.slug}` : '/admin/categories'}
            method={category ? 'put' : 'post'}
            resetOnSuccess={!category}
            onSuccess={onDone}
            className="flex flex-col gap-3"
        >
            {({ errors, processing }) => (
                <>
                    <Field label={t('common.name')} error={errors.name}>
                        <Input name="name" defaultValue={category?.name ?? ''} required />
                    </Field>
                    <Field label={t('common.slug')} hint={t('common.slug_hint')} error={errors.slug}>
                        <Input name="slug" defaultValue={category?.slug ?? ''} />
                    </Field>
                    <Field label={t('categories.parent')} error={errors.parent_id}>
                        <Select name="parent_id" defaultValue={category?.parent_id ?? ''}>
                            <option value="">{t('common.none')}</option>
                            {parents.map((parent) => (
                                <option key={parent.id} value={parent.id}>
                                    {parent.name}
                                </option>
                            ))}
                        </Select>
                    </Field>
                    <Field label={t('common.description')} error={errors.description}>
                        <Textarea name="description" defaultValue={category?.description ?? ''} rows={2} />
                    </Field>
                    <div className="flex gap-2">
                        <Button type="submit" disabled={processing}>
                            {category ? t('common.save') : t('categories.add')}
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

export default function Index({ categories, can_manage }: Props) {
    const { t } = useI18n();
    const [editing, setEditing] = useState<number | null>(null);
    const byId = new Map(categories.map((category) => [category.id, category]));

    const destroy = (category: Category) => {
        if (window.confirm(t('categories.confirm_delete', { name: category.name }))) {
            router.delete(`/admin/categories/${category.slug}`);
        }
    };

    return (
        <>
            <PageHeader title={t('common.categories')} description={t('categories.intro')} />

            <div className="grid gap-6 lg:grid-cols-[320px_minmax(0,1fr)]">
                {can_manage && (
                    <Card title={t('categories.add_title')}>
                        <CategoryForm categories={categories} />
                    </Card>
                )}

                <div>
                    {categories.length === 0 ? (
                        <EmptyState title={t('categories.empty')} />
                    ) : (
                        <div className="overflow-hidden rounded-lg border border-slate-200 bg-white shadow-sm">
                            <table className="w-full text-left text-sm">
                                <thead className="bg-slate-50 text-xs text-slate-500 uppercase">
                                    <tr>
                                        <th className="px-4 py-2.5 font-medium">{t('common.name')}</th>
                                        <th className="px-4 py-2.5 font-medium">{t('common.slug')}</th>
                                        <th className="px-4 py-2.5 font-medium">{t('categories.parent')}</th>
                                        <th className="px-4 py-2.5 font-medium">{t('common.posts')}</th>
                                        {can_manage && <th className="px-4 py-2.5" />}
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-slate-100">
                                    {categories.map((category) => (
                                        <tr key={category.id}>
                                            {editing === category.id ? (
                                                <td colSpan={5} className="px-4 py-3">
                                                    <CategoryForm
                                                        category={category}
                                                        categories={categories}
                                                        onDone={() => setEditing(null)}
                                                    />
                                                </td>
                                            ) : (
                                                <>
                                                    <td className="px-4 py-3 font-medium text-slate-900">
                                                        {category.name}
                                                        {category.description && (
                                                            <p className="text-xs font-normal text-slate-500">
                                                                {category.description}
                                                            </p>
                                                        )}
                                                    </td>
                                                    <td className="px-4 py-3 text-slate-600">
                                                        <a
                                                            href={`/category/${category.slug}`}
                                                            target="_blank"
                                                            rel="noreferrer"
                                                            className="hover:underline"
                                                        >
                                                            {category.slug}
                                                        </a>
                                                    </td>
                                                    <td className="px-4 py-3 text-slate-600">
                                                        {category.parent_id ? byId.get(category.parent_id)?.name : '—'}
                                                    </td>
                                                    <td className="px-4 py-3 text-slate-600">
                                                        {category.posts_count ?? 0}
                                                    </td>
                                                    {can_manage && (
                                                        <td className="px-4 py-3 text-right whitespace-nowrap">
                                                            <button
                                                                type="button"
                                                                onClick={() => setEditing(category.id)}
                                                                className="text-xs text-slate-600 hover:underline"
                                                            >
                                                                {t('common.edit')}
                                                            </button>
                                                            <button
                                                                type="button"
                                                                onClick={() => destroy(category)}
                                                                className="ml-3 text-xs text-red-600 hover:underline"
                                                            >
                                                                {t('common.delete')}
                                                            </button>
                                                        </td>
                                                    )}
                                                </>
                                            )}
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                        </div>
                    )}
                </div>
            </div>
        </>
    );
}

Index.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
