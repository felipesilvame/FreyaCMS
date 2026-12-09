import { useForm } from '@inertiajs/react';
import { useState } from 'react';
import Icon from '@/components/Icon';
import { Button, Card, Field, Input } from '@/components/ui';
import { useI18n } from '@/i18n';

type InstallMethod = 'upload' | 'github';

interface Props {
    /** Where the package is posted: the Plugins screen and the Themes screen each take it. */
    action: string;
    title: string;
    uploadHint: string;
}

/** The form that installs a plugin package, from an uploaded archive or a GitHub repository. */
export default function PackageInstaller({ action, title, uploadHint }: Props) {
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
        form.post(action, {
            forceFormData: true,
            preserveScroll: true,
            onSuccess: () => {
                form.reset();
                setInstalls((count) => count + 1);
            },
        });
    };

    return (
        <Card title={title}>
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
                            <Icon name={option === 'upload' ? 'upload' : 'code'} className="size-4" />
                            {t(`plugins.${option}`)}
                        </Button>
                    ))}
                </div>

                {method === 'upload' ? (
                    <Field hint={uploadHint} error={errors.file}>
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
