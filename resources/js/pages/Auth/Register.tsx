import { Form, Link, usePage } from '@inertiajs/react';
import LanguageSwitcher from '@/components/LanguageSwitcher';
import { Button, Field, Input } from '@/components/ui';
import { useI18n } from '@/i18n';
import type { SharedProps } from '@/types';

export default function Register() {
    const { site } = usePage<SharedProps>().props;
    const { t } = useI18n();

    return (
        <div className="flex min-h-screen items-center justify-center bg-slate-50 px-4">
            <div className="w-full max-w-sm">
                <div className="mb-6 text-center">
                    <Link href="/" className="text-2xl font-semibold text-slate-900">
                        {site.site_title}
                    </Link>
                    <p className="mt-1 text-sm text-slate-500">{t('auth.register_intro')}</p>
                </div>

                <Form
                    action="/register"
                    method="post"
                    className="flex flex-col gap-4 rounded-lg border border-slate-200 bg-white p-6 shadow-sm"
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label={t('common.name')} error={errors.name}>
                                <Input name="name" required autoComplete="name" autoFocus />
                            </Field>
                            <Field label={t('common.email')} error={errors.email}>
                                <Input type="email" name="email" required autoComplete="email" />
                            </Field>
                            <Field label={t('common.password')} error={errors.password}>
                                <Input type="password" name="password" required autoComplete="new-password" />
                            </Field>
                            <Field label={t('auth.confirm_password')} error={errors.password_confirmation}>
                                <Input
                                    type="password"
                                    name="password_confirmation"
                                    required
                                    autoComplete="new-password"
                                />
                            </Field>
                            <Button type="submit" disabled={processing}>
                                {processing ? t('auth.creating') : t('auth.create_account')}
                            </Button>
                        </>
                    )}
                </Form>

                <p className="mt-4 text-center text-sm text-slate-500">
                    {t('auth.already_registered')}{' '}
                    <Link href="/login" className="font-medium text-slate-900 underline">
                        {t('common.sign_in')}
                    </Link>
                </p>

                <div className="mt-6 flex justify-center">
                    <LanguageSwitcher />
                </div>
            </div>
        </div>
    );
}
