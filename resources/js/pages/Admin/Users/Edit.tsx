import { Form, Link } from '@inertiajs/react';
import { Button, Card, Field, Input, PageHeader, Select } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import type { Role, User } from '@/types';

interface Props {
    user: User | null;
    roles: { value: Role; label: string }[];
}

const roleHelp: Record<Role, string> = {
    administrator: 'Full access, including settings, themes, menus and users.',
    editor: 'Publishes and manages every post, page, category and comment.',
    author: 'Writes, publishes and manages their own posts and uploads.',
    contributor: 'Writes drafts and submits them for review. Cannot upload files.',
    subscriber: 'Can sign in, comment and manage their profile.',
};

export default function Edit({ user, roles }: Props) {
    return (
        <div className="max-w-2xl">
            <PageHeader
                title={user ? `Edit ${user.name}` : 'Add user'}
                actions={
                    <Link href="/admin/users" className="text-sm text-slate-600 underline">
                        Back to users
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
                            <Field label="Name" error={errors.name}>
                                <Input name="name" defaultValue={user?.name ?? ''} required />
                            </Field>
                            <Field label="Email" error={errors.email}>
                                <Input type="email" name="email" defaultValue={user?.email ?? ''} required />
                            </Field>
                            <Field label="Role" error={errors.role}>
                                <Select name="role" defaultValue={user?.role ?? 'subscriber'}>
                                    {roles.map((role) => (
                                        <option key={role.value} value={role.value}>
                                            {role.label}
                                        </option>
                                    ))}
                                </Select>
                            </Field>
                            <ul className="rounded-md bg-slate-50 p-3 text-xs text-slate-600">
                                {roles.map((role) => (
                                    <li key={role.value}>
                                        <span className="font-medium text-slate-800">{role.label}:</span>{' '}
                                        {roleHelp[role.value]}
                                    </li>
                                ))}
                            </ul>
                            <Field
                                label={user ? 'New password' : 'Password'}
                                hint={user ? 'Leave empty to keep the current password.' : undefined}
                                error={errors.password}
                            >
                                <Input type="password" name="password" autoComplete="new-password" required={!user} />
                            </Field>
                            <div>
                                <Button type="submit" disabled={processing}>
                                    {user ? 'Save user' : 'Create user'}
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
