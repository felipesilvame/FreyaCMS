import { Link, router } from '@inertiajs/react';
import { useState } from 'react';
import PluginFields from '@/components/PluginFields';
import { Button, Card, PageHeader } from '@/components/ui';
import { useI18n } from '@/i18n';
import AdminLayout from '@/layouts/AdminLayout';
import type { PluginField, PluginSummary, PluginValues } from '@/types';

interface Props {
    plugin: PluginSummary;
    fields: PluginField[];
    settings: PluginValues;
}

export default function Settings({ plugin, fields, settings }: Props) {
    const { t } = useI18n();
    const [values, setValues] = useState<PluginValues>(settings);
    const [error, setError] = useState<string | null>(null);
    const [saving, setSaving] = useState(false);

    const submit = (event: React.FormEvent) => {
        event.preventDefault();
        router.put(
            `/admin/plugins/${plugin.slug}/settings`,
            { settings: values },
            {
                preserveScroll: true,
                onStart: () => {
                    setSaving(true);
                    setError(null);
                },
                onFinish: () => setSaving(false),
                onError: (errors) => setError(errors.settings ?? null),
            },
        );
    };

    return (
        <form onSubmit={submit} className="flex max-w-2xl flex-col gap-6">
            <PageHeader
                title={t('plugins.settings_title', { name: plugin.name })}
                description={plugin.description}
                actions={
                    <Link href="/admin/plugins" className="text-sm text-slate-600 hover:text-slate-900">
                        ← {t('plugins.settings_back')}
                    </Link>
                }
            />

            <Card>
                <PluginFields fields={fields} values={values} onChange={setValues} />
                {error && <p className="mt-3 text-sm text-red-600">{error}</p>}
            </Card>

            <div>
                <Button type="submit" disabled={saving}>
                    {t('plugins.save')}
                </Button>
            </div>
        </form>
    );
}

Settings.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
