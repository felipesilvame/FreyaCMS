import { Form } from '@inertiajs/react';
import LanguageSwitcher from '@/components/LanguageSwitcher';
import { Badge, Button, Card, Field, Input, PageHeader, Textarea } from '@/components/ui';
import { useI18n } from '@/i18n';
import AdminLayout from '@/layouts/AdminLayout';
import type { User } from '@/types';

interface Props {
    profile: User;
}

export default function Show({ profile }: Props) {
    const { t } = useI18n();

    return (
        <div className="flex max-w-2xl flex-col gap-6">
            <PageHeader title={t('profile.title')} description={t('profile.intro')} />

            <Card title={t('profile.card')} actions={<Badge value={profile.role} />}>
                <Form
                    action="/admin/profile"
                    method="put"
                    options={{ preserveScroll: true }}
                    className="flex flex-col gap-4"
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label={t('common.name')} error={errors.name}>
                                <Input name="name" defaultValue={profile.name} required />
                            </Field>
                            <Field label={t('common.email')} error={errors.email}>
                                <Input type="email" name="email" defaultValue={profile.email} required />
                            </Field>
                            <Field label={t('profile.bio')} hint={t('profile.bio_hint')} error={errors.bio}>
                                <Textarea name="bio" defaultValue={profile.bio ?? ''} rows={3} />
                            </Field>
                            <div>
                                <Button type="submit" disabled={processing}>
                                    {t('profile.save')}
                                </Button>
                            </div>
                        </>
                    )}
                </Form>
            </Card>

            <Card title={t('common.language')}>
                <Field label={t('common.language')} hint={t('profile.language_hint')}>
                    <LanguageSwitcher className="w-full px-3 py-2 shadow-sm" />
                </Field>
            </Card>

            <Card title={t('profile.change_password')}>
                <Form
                    action="/admin/profile/password"
                    method="put"
                    resetOnSuccess
                    options={{ preserveScroll: true }}
                    className="flex flex-col gap-4"
                >
                    {({ errors, processing, recentlySuccessful }) => (
                        <>
                            <Field label={t('profile.current_password')} error={errors.current_password}>
                                <Input
                                    type="password"
                                    name="current_password"
                                    autoComplete="current-password"
                                    required
                                />
                            </Field>
                            <Field label={t('profile.new_password')} error={errors.password}>
                                <Input type="password" name="password" autoComplete="new-password" required />
                            </Field>
                            <Field label={t('profile.confirm_new_password')} error={errors.password_confirmation}>
                                <Input
                                    type="password"
                                    name="password_confirmation"
                                    autoComplete="new-password"
                                    required
                                />
                            </Field>
                            <div className="flex items-center gap-3">
                                <Button type="submit" disabled={processing}>
                                    {t('profile.update_password')}
                                </Button>
                                {recentlySuccessful && (
                                    <span className="text-sm text-emerald-700">{t('profile.password_updated')}</span>
                                )}
                            </div>
                        </>
                    )}
                </Form>
            </Card>
        </div>
    );
}

Show.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
