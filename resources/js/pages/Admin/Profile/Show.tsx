import { Form } from '@inertiajs/react';
import { Badge, Button, Card, Field, Input, PageHeader, Textarea } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import type { User } from '@/types';

interface Props {
    profile: User;
}

export default function Show({ profile }: Props) {
    return (
        <div className="flex max-w-2xl flex-col gap-6">
            <PageHeader title="Your profile" description="Update your name, email, bio and password." />

            <Card title="Profile" actions={<Badge value={profile.role} />}>
                <Form
                    action="/admin/profile"
                    method="put"
                    options={{ preserveScroll: true }}
                    className="flex flex-col gap-4"
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label="Name" error={errors.name}>
                                <Input name="name" defaultValue={profile.name} required />
                            </Field>
                            <Field label="Email" error={errors.email}>
                                <Input type="email" name="email" defaultValue={profile.email} required />
                            </Field>
                            <Field
                                label="Bio"
                                hint="Shown with your posts when the theme displays authors."
                                error={errors.bio}
                            >
                                <Textarea name="bio" defaultValue={profile.bio ?? ''} rows={3} />
                            </Field>
                            <div>
                                <Button type="submit" disabled={processing}>
                                    Save profile
                                </Button>
                            </div>
                        </>
                    )}
                </Form>
            </Card>

            <Card title="Change password">
                <Form
                    action="/admin/profile/password"
                    method="put"
                    resetOnSuccess
                    options={{ preserveScroll: true }}
                    className="flex flex-col gap-4"
                >
                    {({ errors, processing, recentlySuccessful }) => (
                        <>
                            <Field label="Current password" error={errors.current_password}>
                                <Input
                                    type="password"
                                    name="current_password"
                                    autoComplete="current-password"
                                    required
                                />
                            </Field>
                            <Field label="New password" error={errors.password}>
                                <Input type="password" name="password" autoComplete="new-password" required />
                            </Field>
                            <Field label="Confirm new password" error={errors.password_confirmation}>
                                <Input
                                    type="password"
                                    name="password_confirmation"
                                    autoComplete="new-password"
                                    required
                                />
                            </Field>
                            <div className="flex items-center gap-3">
                                <Button type="submit" disabled={processing}>
                                    Update password
                                </Button>
                                {recentlySuccessful && (
                                    <span className="text-sm text-emerald-700">Password updated.</span>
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
