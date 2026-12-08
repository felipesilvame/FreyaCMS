import { useForm, usePage } from '@inertiajs/react';
import { Button, Card, Checkbox, Field, Input, PageHeader, Select } from '@/components/ui';
import { useI18n } from '@/i18n';
import AdminLayout from '@/layouts/AdminLayout';
import type { SharedProps } from '@/types';

interface Props {
    pages: { id: number; title: string; slug: string }[];
}

export default function Show({ pages }: Props) {
    const { site } = usePage<SharedProps>().props;
    const { t } = useI18n();

    const form = useForm({
        site_title: site.site_title,
        tagline: site.tagline,
        posts_per_page: site.posts_per_page,
        comments_enabled: site.comments_enabled,
        comment_moderation: site.comment_moderation,
        allow_guest_comments: site.allow_guest_comments,
        show_comments_closed: site.show_comments_closed,
        registration_enabled: site.registration_enabled,
        show_author: site.show_author,
        front_page_id: site.front_page_id,
    });

    const { data, setData, errors, processing } = form;

    const submit = (event: React.FormEvent) => {
        event.preventDefault();
        form.transform((values) => ({ ...values, tagline: values.tagline || null }));
        form.put('/admin/settings', { preserveScroll: true });
    };

    return (
        <form onSubmit={submit} className="flex max-w-3xl flex-col gap-6">
            <PageHeader title={t('settings.title')} description={t('settings.intro')} />

            <Card title={t('settings.general')}>
                <div className="flex flex-col gap-4">
                    <Field label={t('settings.site_title')} error={errors.site_title}>
                        <Input
                            value={data.site_title}
                            onChange={(event) => setData('site_title', event.target.value)}
                            required
                        />
                    </Field>
                    <Field label={t('settings.tagline')} hint={t('settings.tagline_hint')} error={errors.tagline}>
                        <Input value={data.tagline} onChange={(event) => setData('tagline', event.target.value)} />
                    </Field>
                    <Checkbox
                        label={t('settings.show_author')}
                        checked={data.show_author}
                        onChange={(event) => setData('show_author', event.target.checked)}
                    />
                </div>
            </Card>

            <Card title={t('settings.reading')}>
                <div className="flex flex-col gap-4">
                    <Field
                        label={t('settings.front_page')}
                        hint={t('settings.front_page_hint')}
                        error={errors.front_page_id}
                    >
                        <Select
                            value={data.front_page_id ?? ''}
                            onChange={(event) =>
                                setData('front_page_id', event.target.value ? Number(event.target.value) : null)
                            }
                        >
                            <option value="">{t('settings.latest_posts')}</option>
                            {pages.map((page) => (
                                <option key={page.id} value={page.id}>
                                    {page.title} (/{page.slug})
                                </option>
                            ))}
                        </Select>
                    </Field>
                    <Field label={t('settings.posts_per_page')} error={errors.posts_per_page}>
                        <Input
                            type="number"
                            min={1}
                            max={50}
                            value={data.posts_per_page}
                            onChange={(event) => setData('posts_per_page', Number(event.target.value))}
                            className="w-32"
                        />
                    </Field>
                </div>
            </Card>

            <Card title={t('settings.discussion')}>
                <div className="flex flex-col gap-4">
                    <Checkbox
                        label={t('settings.comments_enabled')}
                        description={t('settings.comments_enabled_hint')}
                        checked={data.comments_enabled}
                        onChange={(event) => setData('comments_enabled', event.target.checked)}
                    />
                    <Checkbox
                        label={t('settings.moderation')}
                        description={t('settings.moderation_hint')}
                        checked={data.comment_moderation}
                        disabled={!data.comments_enabled}
                        onChange={(event) => setData('comment_moderation', event.target.checked)}
                    />
                    <Checkbox
                        label={t('settings.guest_comments')}
                        checked={data.allow_guest_comments}
                        disabled={!data.comments_enabled}
                        onChange={(event) => setData('allow_guest_comments', event.target.checked)}
                    />
                    <Checkbox
                        label={t('settings.show_comments_closed')}
                        description={t('settings.show_comments_closed_hint')}
                        checked={data.show_comments_closed}
                        onChange={(event) => setData('show_comments_closed', event.target.checked)}
                    />
                </div>
            </Card>

            <Card title={t('settings.membership')}>
                <Checkbox
                    label={t('settings.registration')}
                    description={t('settings.registration_hint')}
                    checked={data.registration_enabled}
                    onChange={(event) => setData('registration_enabled', event.target.checked)}
                />
            </Card>

            <div>
                <Button type="submit" disabled={processing}>
                    {processing ? t('common.saving') : t('settings.save')}
                </Button>
            </div>
        </form>
    );
}

Show.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
