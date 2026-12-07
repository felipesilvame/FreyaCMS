import { Form, Link } from '@inertiajs/react';
import { Button, Card, Field, Input, PageHeader, Select } from '@/components/ui';
import { useI18n } from '@/i18n';
import AdminLayout from '@/layouts/AdminLayout';
import type { Role, User } from '@/types';

interface Props {
    user: User | null;
    roles: { value: Role }[];
}

export default function Edit({ user, roles }: Props) {
    const { t } = useI18n();

    return (
        <div className="max-w-2xl">
            <PageHeader
                title={user ? t('users.edit', { name: user.name }) : t('users.add')}
                actions={
                    <Link href="/admin/users" className="text-sm text-slate-600 underline">
                        {t('users.back')}
                    </Link>
                }
            />

            <Card>
                <Form
                    action={user ? `/admin/users/${user.id}` : '/admin/users'}
                    method={user ? 'put' : 'post'}
                    className="flex flex-col gap-4"
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label={t('common.name')} error={errors.name}>
                                <Input name="name" defaultValue={user?.name ?? ''} required />
                            </Field>
                            <Field label={t('common.email')} error={errors.email}>
                                <Input type="email" name="email" defaultValue={user?.email ?? ''} required />
                            </Field>
                            <Field label={t('common.role')} error={errors.role}>
                                <Select name="role" defaultValue={user?.role ?? 'subscriber'}>
                                    {roles.map((role) => (
                                        <option key={role.value} value={role.value}>
                                            {t(`roles.${role.value}`)}
                                        </option>
                                    ))}
                                </Select>
                            </Field>
                            <ul className="rounded-md bg-slate-50 p-3 text-xs text-slate-600">
                                {roles.map((role) => (
                                    <li key={role.value}>
                                        <span className="font-medium text-slate-800">{t(`roles.${role.value}`)}:</span>{' '}
                                        {t(`users.role_help.${role.value}`)}
                                    </li>
                                ))}
                            </ul>
                            <Field
                                label={user ? t('users.new_password') : t('common.password')}
                                hint={user ? t('users.keep_password_hint') : undefined}
                                error={errors.password}
                            >
                                <Input type="password" name="password" autoComplete="new-password" required={!user} />
                            </Field>
                            <div>
                                <Button type="submit" disabled={processing}>
                                    {user ? t('users.save') : t('users.create')}
                                </Button>
                            </div>
                        </>
                    )}
                </Form>
            </Card>
        </div>
    );
}

Edit.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
