import { router, useForm } from '@inertiajs/react';
import { useState } from 'react';
import { Button, Card, Checkbox, EmptyState, Field, Input, PageHeader } from '@/components/ui';
import { useI18n } from '@/i18n';
import AdminLayout from '@/layouts/AdminLayout';
import { cn } from '@/lib/utils';
import type { Webhook } from '@/types';

interface Props {
    webhooks: Webhook[];
    /** The event names the site and its enabled plugins announce. */
    events: string[];
}

export default function Index({ webhooks, events }: Props) {
    const { t } = useI18n();
    const [editing, setEditing] = useState<Webhook | null>(null);

    const destroy = (webhook: Webhook) => {
        if (window.confirm(t('webhooks.confirm_delete', { name: webhook.name }))) {
            router.delete(`/admin/webhooks/${webhook.id}`, { preserveScroll: true });
            setEditing(null);
        }
    };

    return (
        <div className="flex max-w-4xl flex-col gap-6">
            <PageHeader title={t('webhooks.title')} description={t('webhooks.intro')} />

            <Card title={editing ? t('webhooks.edit', { name: editing.name }) : t('webhooks.add')}>
                <WebhookForm
                    key={editing?.id ?? 'new'}
                    webhook={editing}
                    events={events}
                    onDone={() => setEditing(null)}
                />
            </Card>

            {webhooks.length === 0 ? (
                <EmptyState title={t('webhooks.empty')}>{t('webhooks.empty_hint')}</EmptyState>
            ) : (
                webhooks.map((webhook) => (
                    <WebhookCard
                        key={webhook.id}
                        webhook={webhook}
                        onEdit={() => {
                            setEditing(webhook);
                            window.scrollTo({ top: 0, behavior: 'smooth' });
                        }}
                        onDelete={() => destroy(webhook)}
                    />
                ))
            )}

            <Card title={t('webhooks.how_title')}>
                <div className="flex flex-col gap-2 text-sm text-slate-700">
                    <p>{t('webhooks.how_delivery')}</p>
                    <pre className="overflow-x-auto rounded-md bg-slate-900 p-3 text-xs text-slate-100">
                        {`POST <url>
Content-Type: application/json
X-Freya-Event: post.published
X-Freya-Signature: sha256=<HMAC-SHA256(body, secret)>

{ "event": "post.published", "sent_at": 1796688000, "payload": { … } }`}
                    </pre>
                    <p>{t('webhooks.how_signature')}</p>
                    <p>{t('webhooks.how_retries')}</p>
                </div>
            </Card>
        </div>
    );
}

Index.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;

function WebhookForm({ webhook, events, onDone }: { webhook: Webhook | null; events: string[]; onDone: () => void }) {
    const { t } = useI18n();
    const [pattern, setPattern] = useState('');
    const form = useForm({
        name: webhook?.name ?? '',
        url: webhook?.url ?? '',
        events: webhook?.events ?? [],
        enabled: webhook?.enabled ?? true,
    });
    const errors = form.errors as Record<string, string | undefined>;
    const chosen = form.data.events;
    // Patterns such as `shop.order.*` aren't in the list of known events, so they get rows of their own.
    const patterns = chosen.filter((event) => !events.includes(event));

    const toggle = (event: string, on: boolean) =>
        form.setData('events', on ? [...chosen, event] : chosen.filter((item) => item !== event));

    const addPattern = () => {
        const value = pattern.trim();

        if (value && !chosen.includes(value)) {
            form.setData('events', [...chosen, value]);
        }
        setPattern('');
    };

    const submit = (event: React.FormEvent) => {
        event.preventDefault();

        const options = {
            preserveScroll: true,
            onSuccess: () => {
                form.reset();
                onDone();
            },
        };

        if (webhook) {
            form.put(`/admin/webhooks/${webhook.id}`, options);
        } else {
            form.post('/admin/webhooks', options);
        }
    };

    return (
        <form onSubmit={submit} className="flex flex-col gap-4">
            <div className="grid gap-4 sm:grid-cols-2">
                <Field label={t('common.name')} error={errors.name}>
                    <Input
                        value={form.data.name}
                        onChange={(event) => form.setData('name', event.target.value)}
                        placeholder={t('webhooks.name_placeholder')}
                        required
                    />
                </Field>
                <Field label={t('webhooks.url')} hint={t('webhooks.url_hint')} error={errors.url}>
                    <Input
                        type="url"
                        value={form.data.url}
                        onChange={(event) => form.setData('url', event.target.value)}
                        placeholder="https://"
                        required
                    />
                </Field>
            </div>

            <fieldset className="flex flex-col gap-2">
                <legend className="mb-1.5 text-sm font-medium text-slate-700">{t('webhooks.events')}</legend>
                <div className="grid gap-2 sm:grid-cols-2">
                    {events.map((event) => (
                        <Checkbox
                            key={event}
                            label={event}
                            checked={chosen.includes(event)}
                            onChange={(change) => toggle(event, change.target.checked)}
                        />
                    ))}
                    {patterns.map((event) => (
                        <Checkbox
                            key={event}
                            label={event}
                            description={event.includes('*') ? t('webhooks.pattern') : undefined}
                            checked
                            onChange={() => toggle(event, false)}
                        />
                    ))}
                </div>
                <div className="mt-1 flex flex-wrap items-end gap-2">
                    <Field label={t('webhooks.add_pattern')} hint={t('webhooks.add_pattern_hint')} className="min-w-64">
                        <Input
                            value={pattern}
                            onChange={(event) => setPattern(event.target.value)}
                            onKeyDown={(event) => {
                                if (event.key === 'Enter') {
                                    event.preventDefault();
                                    addPattern();
                                }
                            }}
                            placeholder="shop.order.*"
                        />
                    </Field>
                    <Button variant="secondary" onClick={addPattern} disabled={!pattern.trim()} className="mb-5">
                        {t('webhooks.add_pattern_button')}
                    </Button>
                </div>
                {errors.events && <span className="text-xs text-red-600">{errors.events}</span>}
            </fieldset>

            <Checkbox
                label={t('webhooks.enabled')}
                description={t('webhooks.enabled_hint')}
                checked={form.data.enabled}
                onChange={(event) => form.setData('enabled', event.target.checked)}
            />

            <div className="flex gap-2">
                <Button type="submit" disabled={form.processing || chosen.length === 0}>
                    {form.processing ? t('common.saving') : webhook ? t('webhooks.save') : t('webhooks.create')}
                </Button>
                {webhook && (
                    <Button variant="ghost" onClick={onDone}>
                        {t('common.cancel')}
                    </Button>
                )}
            </div>
        </form>
    );
}

function WebhookCard({ webhook, onEdit, onDelete }: { webhook: Webhook; onEdit: () => void; onDelete: () => void }) {
    const { t, formatDate } = useI18n();
    const [copied, setCopied] = useState(false);
    const delivered = webhook.last_status !== null && webhook.last_status >= 200 && webhook.last_status < 300;

    const copy = () => {
        void navigator.clipboard?.writeText(webhook.secret).then(() => {
            setCopied(true);
            window.setTimeout(() => setCopied(false), 2000);
        });
    };

    return (
        <section className="rounded-lg border border-slate-200 bg-white shadow-sm">
            <div className="flex flex-wrap items-start justify-between gap-4 p-5">
                <div className="min-w-0">
                    <h2 className="flex flex-wrap items-center gap-2 text-base font-semibold text-slate-900">
                        {webhook.name}
                        <span
                            className={cn(
                                'rounded-full px-2 py-0.5 text-xs font-medium',
                                webhook.enabled ? 'bg-emerald-100 text-emerald-800' : 'bg-slate-100 text-slate-600',
                            )}
                        >
                            {webhook.enabled ? t('webhooks.on') : t('webhooks.off')}
                        </span>
                    </h2>
                    <p className="mt-0.5 text-sm break-all text-slate-600">{webhook.url}</p>
                    <p className="mt-2 flex flex-wrap gap-1">
                        {webhook.events.map((event) => (
                            <code key={event} className="rounded bg-slate-100 px-1.5 py-0.5 text-xs text-slate-700">
                                {event}
                            </code>
                        ))}
                    </p>
                </div>
                <div className="flex gap-2">
                    <Button variant="secondary" onClick={onEdit}>
                        {t('common.edit')}
                    </Button>
                    <Button variant="danger" onClick={onDelete}>
                        {t('common.delete')}
                    </Button>
                </div>
            </div>

            <dl className="grid gap-x-6 gap-y-2 border-t border-slate-100 px-5 py-3 text-sm sm:grid-cols-3">
                <div>
                    <dt className="text-xs font-medium text-slate-500 uppercase">{t('webhooks.last_delivery')}</dt>
                    <dd className="mt-0.5">
                        {webhook.last_delivered_at === null ? (
                            <span className="text-slate-500">{t('webhooks.never')}</span>
                        ) : (
                            <>
                                <span
                                    className={cn(
                                        'rounded-full px-2 py-0.5 text-xs font-medium',
                                        delivered ? 'bg-emerald-100 text-emerald-800' : 'bg-red-100 text-red-800',
                                    )}
                                >
                                    {webhook.last_status ?? t('webhooks.unreachable')}
                                </span>{' '}
                                <span className="text-slate-500">{formatDate(webhook.last_delivered_at, true)}</span>
                            </>
                        )}
                    </dd>
                </div>
                <div>
                    <dt className="text-xs font-medium text-slate-500 uppercase">{t('webhooks.failures')}</dt>
                    <dd className={cn('mt-0.5', webhook.failures > 0 ? 'text-red-700' : 'text-slate-700')}>
                        {webhook.failures}
                    </dd>
                </div>
                <div className="min-w-0">
                    <dt className="text-xs font-medium text-slate-500 uppercase">{t('webhooks.secret')}</dt>
                    <dd className="mt-0.5 flex items-center gap-2">
                        <input
                            readOnly
                            value={webhook.secret}
                            aria-label={t('webhooks.secret')}
                            onFocus={(event) => event.target.select()}
                            className="min-w-0 flex-1 rounded border border-slate-200 bg-slate-50 px-2 py-1 font-mono text-xs text-slate-700"
                        />
                        <Button variant="secondary" className="px-2 py-1 text-xs" onClick={copy}>
                            {copied ? t('webhooks.copied') : t('webhooks.copy')}
                        </Button>
                    </dd>
                </div>
            </dl>
        </section>
    );
}
