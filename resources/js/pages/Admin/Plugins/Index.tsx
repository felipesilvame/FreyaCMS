import { Link, router, useForm } from '@inertiajs/react';
import { useRef, useState } from 'react';
import { Button, Card, EmptyState, Field, Input, PageHeader } from '@/components/ui';
import { useI18n } from '@/i18n';
import type { MessageKey } from '@/i18n';
import AdminLayout from '@/layouts/AdminLayout';
import { cn } from '@/lib/utils';
import type { PluginSummary } from '@/types';

interface Props {
    plugins: PluginSummary[];
    problems: string[];
}

type InstallMethod = 'upload' | 'github';

export default function Index({ plugins, problems }: Props) {
    const { t } = useI18n();

    return (
        <div className="flex max-w-4xl flex-col gap-6">
            <PageHeader title={t('plugins.title')} description={t('plugins.intro')} />

            <InstallCard />

            {problems.length > 0 && (
                <div className="rounded-lg border border-amber-300 bg-amber-50 p-4 text-sm text-amber-900">
                    <p className="font-medium">{t('plugins.problems')}</p>
                    <ul className="mt-1 list-disc pl-5">
                        {problems.map((problem) => (
                            <li key={problem}>{problem}</li>
                        ))}
                    </ul>
                </div>
            )}

            {plugins.length === 0 ? (
                <EmptyState title={t('plugins.empty')}>{t('plugins.empty_hint')}</EmptyState>
            ) : (
                plugins.map((plugin) => <PluginCard key={plugin.slug} plugin={plugin} />)
            )}
        </div>
    );
}

function InstallCard() {
    const { t } = useI18n();
    const [method, setMethod] = useState<InstallMethod>('upload');
    // A file input can't be cleared through its value, so a finished install swaps in a fresh one.
    const [installs, setInstalls] = useState(0);
    const form = useForm<{ file: File | null; repository: string; tag: string }>({
        file: null,
        repository: '',
        tag: '',
    });
    const errors = form.errors as Record<string, string | undefined>;

    const submit = (event: React.FormEvent) => {
        event.preventDefault();
        form.transform((data) =>
            method === 'upload' ? { file: data.file } : { repository: data.repository, tag: data.tag || null },
        );
        form.post('/admin/plugins', {
            forceFormData: true,
            preserveScroll: true,
            onSuccess: () => {
                form.reset();
                setInstalls((count) => count + 1);
            },
        });
    };

    return (
        <Card title={t('plugins.install')}>
            <form onSubmit={submit} className="flex flex-col gap-4">
                <div className="flex gap-1" role="tablist">
                    {(['upload', 'github'] as const).map((option) => (
                        <Button
                            key={option}
                            role="tab"
                            aria-selected={method === option}
                            variant={method === option ? 'primary' : 'secondary'}
                            onClick={() => setMethod(option)}
                        >
                            {t(`plugins.${option}`)}
                        </Button>
                    ))}
                </div>

                {method === 'upload' ? (
                    <Field hint={t('plugins.upload_hint')} error={errors.file}>
                        <input
                            key={installs}
                            type="file"
                            accept=".zip,.tar.gz,.tgz,application/zip,application/gzip"
                            onChange={(event) => form.setData('file', event.target.files?.[0] ?? null)}
                            className="text-sm"
                        />
                    </Field>
                ) : (
                    <div className="grid gap-4 sm:grid-cols-2">
                        <Field
                            label={t('plugins.repository')}
                            hint={t('plugins.repository_hint')}
                            error={errors.repository}
                        >
                            <Input
                                value={form.data.repository}
                                onChange={(event) => form.setData('repository', event.target.value)}
                                placeholder="owner/name"
                            />
                        </Field>
                        <Field label={t('plugins.tag')} hint={t('plugins.tag_hint')} error={errors.tag}>
                            <Input
                                value={form.data.tag}
                                onChange={(event) => form.setData('tag', event.target.value)}
                                placeholder="v1.0.0"
                            />
                        </Field>
                    </div>
                )}

                {errors.plugin && <p className="text-sm text-red-600">{errors.plugin}</p>}

                <div>
                    <Button
                        type="submit"
                        disabled={form.processing || (method === 'upload' ? !form.data.file : !form.data.repository)}
                    >
                        {form.processing ? t('plugins.installing') : t('plugins.install_button')}
                    </Button>
                </div>
            </form>
        </Card>
    );
}

function PluginCard({ plugin }: { plugin: PluginSummary }) {
    const { t } = useI18n();
    const fileInput = useRef<HTMLInputElement>(null);
    const [error, setError] = useState<string | null>(null);
    const [busy, setBusy] = useState(false);
    const base = `/admin/plugins/${plugin.slug}`;

    const options = {
        preserveScroll: true,
        onStart: () => {
            setBusy(true);
            setError(null);
        },
        onFinish: () => setBusy(false),
        onError: (errors: Record<string, string>) => setError(errors.plugin ?? errors.file ?? null),
    };

    const enable = () => {
        if (window.confirm(t('plugins.confirm_enable', { name: plugin.name }))) {
            router.post(`${base}/activation`, {}, options);
        }
    };

    const destroy = () => {
        if (window.confirm(t('plugins.confirm_delete', { name: plugin.name }))) {
            router.delete(base, options);
        }
    };

    const rollBack = () => {
        const version = plugin.previous_version ?? '';
        if (window.confirm(t('plugins.confirm_rollback', { name: plugin.name, version }))) {
            router.post(`${base}/rollback`, {}, options);
        }
    };

    const updateFrom = (file: File | null) => {
        if (file) router.post(base, { _method: 'put', file }, { ...options, forceFormData: true });
    };

    // The site's own events have friendly names; another plugin's event is shown as it is written.
    const eventName = (event: string) => {
        const key = `plugins.events.${event.replace('.', '_')}` as MessageKey;
        const name = t(key);

        return name === key ? event : name;
    };
    const schedule = plugin.hooks.schedule ?? [];

    const permissions = [
        plugin.permissions.scripts && { text: t('plugins.permission_scripts'), strong: true },
        plugin.permissions.http.length > 0 && {
            text: t('plugins.permission_http', { hosts: plugin.permissions.http.join(', ') }),
        },
        plugin.permissions.storage && { text: t('plugins.permission_storage') },
        plugin.permissions.database && { text: t('plugins.permission_database', { count: plugin.tables }) },
        plugin.permissions.mail && { text: t('plugins.permission_mail') },
        plugin.mount && { text: t('plugins.permission_mount', { path: plugin.mount }) },
        plugin.capabilities.length > 0 && {
            text: t('plugins.permission_screens', { capabilities: plugin.capabilities.join(', ') }),
        },
        plugin.roles.length > 0 && { text: t('plugins.permission_roles', { roles: plugin.roles.join(', ') }) },
        plugin.hooks.post_saving && { text: t('plugins.permission_post_saving') },
        plugin.hooks.events.length > 0 && {
            text: t('plugins.permission_events', { events: plugin.hooks.events.map(eventName).join(', ') }),
        },
        (plugin.hooks.filters ?? []).length > 0 && {
            text: t('plugins.permission_filters', { filters: plugin.hooks.filters.join(', ') }),
        },
        schedule.length > 0 && {
            text: t(schedule.includes('hourly') ? 'plugins.permission_hourly' : 'plugins.permission_daily'),
        },
        plugin.hooks.sitemap && { text: t('plugins.permission_sitemap') },
        plugin.hooks.upgrade && { text: t('plugins.permission_upgrade') },
        plugin.hooks.menu_links && { text: t('plugins.permission_menu_links') },
        plugin.emits.length > 0 && {
            text: t('plugins.permission_emits', {
                events: plugin.emits.map((event) => `${plugin.slug}.${event}`).join(', '),
            }),
        },
    ].filter((line): line is { text: string; strong?: boolean } => Boolean(line));

    const status = plugin.enabled ? 'on' : plugin.needs_approval ? 'needs_approval' : 'off';

    return (
        <section className="rounded-lg border border-slate-200 bg-white shadow-sm">
            <div className="flex flex-wrap items-start justify-between gap-4 p-5">
                <div className="flex min-w-0 gap-3">
                    <img
                        src={`/plugins/${plugin.slug}/icon.svg?v=${plugin.version}`}
                        alt=""
                        className="size-10 shrink-0 rounded-md border border-slate-200 bg-slate-50 object-contain p-1.5"
                        onError={(event) => (event.currentTarget.style.visibility = 'hidden')}
                    />
                    <div className="min-w-0">
                        <h2 className="flex flex-wrap items-center gap-2 text-base font-semibold text-slate-900">
                            {plugin.name}
                            <span
                                className={cn(
                                    'rounded-full px-2 py-0.5 text-xs font-medium',
                                    status === 'on' && 'bg-emerald-100 text-emerald-800',
                                    status === 'off' && 'bg-slate-100 text-slate-600',
                                    status === 'needs_approval' && 'bg-amber-100 text-amber-800',
                                )}
                            >
                                {t(`plugins.${status}`)}
                            </span>
                        </h2>
                        <p className="text-xs text-slate-500">
                            {t('plugins.version', { version: plugin.version })}
                            {plugin.author && <> · {t('plugins.by', { author: plugin.author })}</>}
                            {' · '}
                            {t(`plugins.sources.${plugin.source}`)}
                            {plugin.repository && <> ({plugin.repository})</>}
                        </p>
                        {plugin.description && <p className="mt-2 text-sm text-slate-700">{plugin.description}</p>}
                        {plugin.blocks.length > 0 && (
                            <p className="mt-1 text-sm text-slate-600">
                                {t('plugins.adds_blocks', { blocks: plugin.blocks.join(', ') })}
                            </p>
                        )}
                    </div>
                </div>
                <div className="flex flex-wrap gap-2">
                    {plugin.enabled ? (
                        <Button
                            variant="secondary"
                            disabled={busy}
                            onClick={() => router.delete(`${base}/activation`, options)}
                        >
                            {t('plugins.disable')}
                        </Button>
                    ) : (
                        <Button disabled={busy} onClick={enable}>
                            {plugin.needs_approval ? t('plugins.approve') : t('plugins.enable')}
                        </Button>
                    )}
                    {plugin.home && (
                        <Link
                            href={plugin.home}
                            className="inline-flex items-center rounded-md border border-slate-300 px-3 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50"
                        >
                            {t('plugins.open')}
                        </Link>
                    )}
                    {plugin.has_settings && (
                        <Link
                            href={`${base}/settings`}
                            className="inline-flex items-center rounded-md border border-slate-300 px-3 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50"
                        >
                            {t('plugins.settings')}
                        </Link>
                    )}
                </div>
            </div>

            <div className="border-t border-slate-100 px-5 py-3 text-sm">
                <p className="text-xs font-semibold tracking-wide text-slate-500 uppercase">
                    {t('plugins.permissions')}
                </p>
                {permissions.length === 0 ? (
                    <p className="mt-1 text-slate-600">{t('plugins.permission_none')}</p>
                ) : (
                    <ul className="mt-1 list-disc pl-5 text-slate-700">
                        {permissions.map((line) => (
                            <li key={line.text} className={cn(line.strong && 'font-semibold text-red-700')}>
                                {line.text}
                            </li>
                        ))}
                    </ul>
                )}
            </div>

            <div className="flex flex-wrap items-center gap-2 border-t border-slate-100 px-5 py-3">
                <input
                    ref={fileInput}
                    type="file"
                    accept=".zip,.tar.gz,.tgz,application/zip,application/gzip"
                    className="hidden"
                    onChange={(event) => {
                        updateFrom(event.target.files?.[0] ?? null);
                        event.target.value = '';
                    }}
                />
                <Button
                    variant="secondary"
                    className="px-2 py-1 text-xs"
                    disabled={busy}
                    onClick={() => fileInput.current?.click()}
                >
                    {t('plugins.update_upload')}
                </Button>
                {plugin.repository && (
                    <Button
                        variant="secondary"
                        className="px-2 py-1 text-xs"
                        disabled={busy}
                        onClick={() => router.put(base, {}, options)}
                    >
                        {t('plugins.update_github')}
                    </Button>
                )}
                {plugin.previous_version && (
                    <Button variant="secondary" className="px-2 py-1 text-xs" disabled={busy} onClick={rollBack}>
                        {t('plugins.rollback', { version: plugin.previous_version })}
                    </Button>
                )}
                <Button
                    variant="ghost"
                    className="ml-auto px-2 py-1 text-xs text-red-600"
                    disabled={busy}
                    onClick={destroy}
                >
                    {t('plugins.delete')}
                </Button>
            </div>

            {error && <p className="border-t border-red-100 bg-red-50 px-5 py-2 text-sm text-red-700">{error}</p>}
        </section>
    );
}

Index.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
