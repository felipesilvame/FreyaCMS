import { Link } from '@inertiajs/react';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

const titles: Record<number, string> = {
    403: 'You are not allowed to do that',
    404: 'Page not found',
    419: 'Your session expired',
    429: 'Too many requests',
    500: 'Something went wrong',
    503: 'We are down for maintenance',
};

export default function Error({ error }: Props) {
    return (
        <div className="flex min-h-screen items-center justify-center bg-white px-6 text-[#1b1b18]">
            <main className="max-w-md text-center">
                <p className="text-sm font-medium text-[#706f6c]">{error.status}</p>
                <h1 className="mt-2 text-3xl font-semibold">{titles[error.status] ?? 'Error'}</h1>
                <p className="mt-3 text-[#706f6c]">{error.message}</p>
                <Link
                    href="/"
                    className="mt-6 inline-block rounded-md bg-[#1b1b18] px-4 py-2 text-sm font-medium text-white"
                >
                    Back to the home page
                </Link>
            </main>
        </div>
    );
}
