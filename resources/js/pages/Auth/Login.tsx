import { Form, Link, usePage } from '@inertiajs/react';
import { Button, Checkbox, Field, Input } from '@/components/ui';
import type { SharedProps } from '@/types';

interface Props {
    can_register: boolean;
}

export default function Login({ can_register }: Props) {
    const { site, status } = usePage<SharedProps>().props;

    return (
        <div className="flex min-h-screen items-center justify-center bg-slate-50 px-4">
            <div className="w-full max-w-sm">
                <div className="mb-6 text-center">
                    <Link href="/" className="text-2xl font-semibold text-slate-900">
                        {site.site_title}
                    </Link>
                    <p className="mt-1 text-sm text-slate-500">Sign in to manage your site</p>
                </div>

                {status && <p className="mb-4 rounded-md bg-emerald-50 px-3 py-2 text-sm text-emerald-800">{status}</p>}

                <Form
                    action="/login"
                    method="post"
                    className="flex flex-col gap-4 rounded-lg border border-slate-200 bg-white p-6 shadow-sm"
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label="Email" error={errors.email}>
                                <Input type="email" name="email" required autoComplete="username" autoFocus />
                            </Field>
                            <Field label="Password" error={errors.password}>
                                <Input type="password" name="password" required autoComplete="current-password" />
                            </Field>
                            <Checkbox name="remember" value="1" label="Remember me" />
                            <Button type="submit" disabled={processing}>
                                {processing ? 'Signing in…' : 'Sign in'}
                            </Button>
                        </>
                    )}
                </Form>

                {can_register && (
                    <p className="mt-4 text-center text-sm text-slate-500">
                        No account yet?{' '}
                        <Link href="/register" className="font-medium text-slate-900 underline">
                            Register
                        </Link>
                    </p>
                )}
            </div>
        </div>
    );
}
