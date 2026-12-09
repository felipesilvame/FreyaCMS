import { Link, router } from '@inertiajs/react';
import { useState } from 'react';
import Pagination from '@/components/Pagination';
import Icon from '@/components/Icon';
import { Badge, Button, EmptyState, Input, LinkButton, PageHeader, Select } from '@/components/ui';
import { useI18n } from '@/i18n';
import AdminLayout from '@/layouts/AdminLayout';
import type { Paginated, Role, User } from '@/types';

interface Props {
    users: Paginated<User>;
    filters: { role: Role | null; q: string };
    roles: { value: Role }[];
}

export default function Index({ users, filters, roles }: Props) {
    const { t, formatDate } = useI18n();
    const [query, setQuery] = useState(filters.q);

    const visit = (role: string | null, q: string) => {
        const params: Record<string, string> = {};
        if (role) params.role = role;
        if (q) params.q = q;
        router.get('/admin/users', params, { preserveState: true, replace: true });
    };

    const destroy = (user: User) => {
        if (window.confirm(t('users.confirm_delete', { name: user.name }))) {
            router.delete(`/admin/users/${user.id}`);
        }
    };

    return (
        <>
            <PageHeader
                title={t('users.title')}
                description={t('users.intro')}
                actions={
                    <LinkButton href="/admin/users/create">
                        <Icon name="add" className="size-4" />
                        {t('users.add')}
                    </LinkButton>
                }
            />

            <div className="mb-4 flex flex-wrap items-center gap-2">
                <Select
                    value={filters.role ?? ''}
                    onChange={(event) => visit(event.target.value || null, query)}
                    className="w-auto"
                >
                    <option value="">{t('users.all_roles')}</option>
                    {roles.map((role) => (
                        <option key={role.value} value={role.value}>
                            {t(`roles.${role.value}`)}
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
                        placeholder={t('users.search')}
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        className="w-64"
                    />
                    <Button variant="secondary" type="submit">
                        {t('common.search')}
                    </Button>
                </form>
            </div>

            {users.data.length === 0 ? (
                <EmptyState title={t('users.empty')} />
            ) : (
                <div className="overflow-x-auto rounded-lg border border-slate-200 bg-white shadow-sm">
                    <table className="w-full text-left text-sm">
                        <thead className="bg-slate-50 text-xs text-slate-500 uppercase">
                            <tr>
                                <th className="px-4 py-2.5 font-medium">{t('common.name')}</th>
                                <th className="px-4 py-2.5 font-medium">{t('common.role')}</th>
                                <th className="px-4 py-2.5 font-medium">{t('common.posts')}</th>
                                <th className="px-4 py-2.5 font-medium">{t('users.joined')}</th>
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
                                            {t('common.edit')}
                                        </Link>
                                        <button
                                            type="button"
                                            onClick={() => destroy(user)}
                                            className="ml-3 text-xs text-red-600 hover:underline"
                                        >
                                            {t('common.delete')}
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
