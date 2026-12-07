import { Link, router } from '@inertiajs/react';
import { useState } from 'react';
import Pagination from '@/components/Pagination';
import { Badge, Button, EmptyState, Input, LinkButton, PageHeader, Select } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { formatDate } from '@/lib/utils';
import type { Paginated, Role, User } from '@/types';

interface Props {
    users: Paginated<User>;
    filters: { role: Role | null; q: string };
    roles: { value: Role; label: string }[];
}

export default function Index({ users, filters, roles }: Props) {
    const [query, setQuery] = useState(filters.q);

    const visit = (role: string | null, q: string) => {
        const params: Record<string, string> = {};
        if (role) params.role = role;
        if (q) params.q = q;
        router.get('/admin/users', params, { preserveState: true, replace: true });
    };

    const destroy = (user: User) => {
        if (window.confirm(`Delete ${user.name}? Their posts are deleted too.`)) {
            router.delete(`/admin/users/${user.id}`);
        }
    };

    return (
        <>
            <PageHeader
                title="Users"
                description="Manage accounts and their roles."
                actions={<LinkButton href="/admin/users/create">Add user</LinkButton>}
            />

            <div className="mb-4 flex flex-wrap items-center gap-2">
                <Select
                    value={filters.role ?? ''}
                    onChange={(event) => visit(event.target.value || null, query)}
                    className="w-auto"
                >
                    <option value="">All roles</option>
                    {roles.map((role) => (
                        <option key={role.value} value={role.value}>
                            {role.label}
                        </option>
                    ))}
                </Select>
                <form
                    onSubmit={(event) => {
                        event.preventDefault();
                        visit(filters.role, query);
                    }}
                    className="flex gap-2"
                >
                    <Input
                        type="search"
                        placeholder="Search by name or email…"
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        className="w-64"
                    />
                    <Button variant="secondary" type="submit">
                        Search
                    </Button>
                </form>
            </div>

            {users.data.length === 0 ? (
                <EmptyState title="No users match" />
            ) : (
                <div className="overflow-x-auto rounded-lg border border-slate-200 bg-white shadow-sm">
                    <table className="w-full text-left text-sm">
                        <thead className="bg-slate-50 text-xs text-slate-500 uppercase">
                            <tr>
                                <th className="px-4 py-2.5 font-medium">Name</th>
                                <th className="px-4 py-2.5 font-medium">Role</th>
                                <th className="px-4 py-2.5 font-medium">Posts</th>
                                <th className="px-4 py-2.5 font-medium">Joined</th>
                                <th className="px-4 py-2.5" />
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100">
                            {users.data.map((user) => (
                                <tr key={user.id}>
                                    <td className="px-4 py-3">
                                        <Link
                                            href={`/admin/users/${user.id}/edit`}
                                            className="font-medium text-slate-900 hover:underline"
                                        >
                                            {user.name}
                                        </Link>
                                        <p className="text-xs text-slate-500">{user.email}</p>
                                    </td>
                                    <td className="px-4 py-3">
                                        <Badge value={user.role} />
                                    </td>
                                    <td className="px-4 py-3 text-slate-600">{user.posts_count ?? 0}</td>
                                    <td className="px-4 py-3 text-slate-600">{formatDate(user.created_at)}</td>
                                    <td className="px-4 py-3 text-right whitespace-nowrap">
                                        <Link
                                            href={`/admin/users/${user.id}/edit`}
                                            className="text-xs text-slate-600 hover:underline"
                                        >
                                            Edit
                                        </Link>
                                        <button
                                            type="button"
                                            onClick={() => destroy(user)}
                                            className="ml-3 text-xs text-red-600 hover:underline"
                                        >
                                            Delete
                                        </button>
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            )}

            <Pagination paginator={users} className="mt-4" />
        </>
    );
}

Index.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
