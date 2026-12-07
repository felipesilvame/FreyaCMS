import { Form, Link, usePage } from '@inertiajs/react';
import { Button, Field, Input } from '@/components/ui';
import type { SharedProps } from '@/types';

export default function Register() {
    const { site } = usePage<SharedProps>().props;

    return (
        <div className="flex min-h-screen items-center justify-center bg-slate-50 px-4">
            <div className="w-full max-w-sm">
                <div className="mb-6 text-center">
                    <Link href="/" className="text-2xl font-semibold text-slate-900">
                        {site.site_title}
                    </Link>
                    <p className="mt-1 text-sm text-slate-500">Create an account</p>
                </div>

                <Form
                    action="/register"
                    method="post"
                    className="flex flex-col gap-4 rounded-lg border border-slate-200 bg-white p-6 shadow-sm"
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label="Name" error={errors.name}>
                                <Input name="name" required autoComplete="name" autoFocus />
                            </Field>
                            <Field label="Email" error={errors.email}>
                                <Input type="email" name="email" required autoComplete="email" />
                            </Field>
                            <Field label="Password" error={errors.password}>
                                <Input type="password" name="password" required autoComplete="new-password" />
                            </Field>
                            <Field label="Confirm password" error={errors.password_confirmation}>
                                <Input
                                    type="password"
                                    name="password_confirmation"
                                    required
                                    autoComplete="new-password"
                                />
                            </Field>
                            <Button type="submit" disabled={processing}>
                                {processing ? 'Creating…' : 'Create account'}
                            </Button>
                        </>
                    )}
                </Form>

                <p className="mt-4 text-center text-sm text-slate-500">
                    Already registered?{' '}
                    <Link href="/login" className="font-medium text-slate-900 underline">
                        Sign in
                    </Link>
                </p>
            </div>
        </div>
    );
}
