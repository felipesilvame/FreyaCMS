import { useForm, usePage } from '@inertiajs/react';
import { Button, Card, Checkbox, Field, Input, PageHeader, Textarea } from '@/components/ui';
import { useI18n } from '@/i18n';
import AdminLayout from '@/layouts/AdminLayout';
import { cn } from '@/lib/utils';
import type { FontName, PageChrome, SharedProps, ThemeName } from '@/types';

interface Props {
    themes: { name: ThemeName }[];
}

const fonts: { value: FontName; className: string }[] = [
    { value: 'sans', className: 'font-sans' },
    { value: 'serif', className: 'font-serif' },
    { value: 'mono', className: 'font-mono' },
];

type ErrorClass = 'client' | 'server';

const chromeParts: (keyof PageChrome)[] = ['show_header', 'show_navigation', 'show_footer'];

export default function Show({ themes }: Props) {
    const { site } = usePage<SharedProps>().props;
    const { t } = useI18n();

    const form = useForm({
        theme: site.theme,
        accent_color: site.accent_color,
        font: site.font,
        footer_text: site.footer_text,
        error_pages: site.error_pages,
    });

    const toggleChrome = (errorClass: ErrorClass, part: keyof PageChrome, shown: boolean) =>
        setData('error_pages', {
            ...data.error_pages,
            [errorClass]: { ...data.error_pages[errorClass], [part]: shown },
        });

    const { data, setData, errors, processing } = form;

    const submit = (event: React.FormEvent) => {
        event.preventDefault();
        form.transform((values) => ({ ...values, footer_text: values.footer_text || null }));
        form.put('/admin/theme', { preserveScroll: true });
    };

    return (
        <form onSubmit={submit} className="flex max-w-4xl flex-col gap-6">
            <PageHeader title={t('theme.title')} description={t('theme.intro')} />

            <Card title={t('theme.title')}>
                <div className="grid gap-3 sm:grid-cols-2">
                    {themes.map((theme) => (
                        <label
                            key={theme.name}
                            className={cn(
                                'flex cursor-pointer gap-3 rounded-lg border p-4 transition',
                                data.theme === theme.name
                                    ? 'border-slate-900 ring-2 ring-slate-900/10'
                                    : 'border-slate-200 hover:border-slate-400',
                            )}
                        >
                            <input
                                type="radio"
                                name="theme"
                                value={theme.name}
                                checked={data.theme === theme.name}
                                onChange={() => setData('theme', theme.name)}
                                className="mt-1"
                            />
                            <span className="flex-1">
                                <span className="block text-sm font-semibold text-slate-900">
                                    {t(`theme.themes.${theme.name}.name`)}
                                </span>
                                <span className="block text-xs text-slate-500">
                                    {t(`theme.themes.${theme.name}.description`)}
                                </span>
                                <span
                                    data-theme={theme.name}
                                    style={{ '--accent': data.accent_color } as React.CSSProperties}
                                    className="mt-3 block rounded-md border border-site-border bg-site-bg p-3 text-site-fg"
                                >
                                    <span className="block h-2 w-16 rounded bg-accent" />
                                    <span className="mt-2 block h-1.5 w-full rounded bg-site-muted/40" />
                                    <span className="mt-1 block h-1.5 w-3/4 rounded bg-site-muted/40" />
                                </span>
                            </span>
                        </label>
                    ))}
                </div>
                {errors.theme && <p className="mt-2 text-xs text-red-600">{errors.theme}</p>}
            </Card>

            <Card title={t('theme.typography')}>
                <div className="grid gap-4 sm:grid-cols-2">
                    <Field label={t('theme.accent_color')} error={errors.accent_color}>
                        <div className="flex items-center gap-2">
                            <input
                                type="color"
                                value={data.accent_color}
                                onChange={(event) => setData('accent_color', event.target.value)}
                                className="h-9 w-12 rounded border border-slate-300"
                                aria-label={t('theme.pick_accent_color')}
                            />
                            <Input
                                value={data.accent_color}
                                onChange={(event) => setData('accent_color', event.target.value)}
                                pattern="#[0-9a-fA-F]{6}"
                            />
                        </div>
                    </Field>
                    <Field label={t('theme.font')} error={errors.font}>
                        <div className="flex flex-col gap-2">
                            {fonts.map((font) => (
                                <label
                                    key={font.value}
                                    className={cn('flex items-center gap-2 text-sm', font.className)}
                                >
                                    <input
                                        type="radio"
                                        name="font"
                                        value={font.value}
                                        checked={data.font === font.value}
                                        onChange={() => setData('font', font.value)}
                                    />
                                    {t(`theme.fonts.${font.value}`)}
                                </label>
                            ))}
                        </div>
                    </Field>
                </div>
            </Card>

            <Card title={t('theme.footer')}>
                <Field label={t('theme.footer_text')} hint={t('theme.footer_text_hint')} error={errors.footer_text}>
                    <Textarea
                        value={data.footer_text}
                        onChange={(event) => setData('footer_text', event.target.value)}
                        rows={2}
                    />
                </Field>
            </Card>

            <Card title={t('theme.error_pages')}>
                <p className="mb-4 text-sm text-slate-500">{t('theme.error_pages_hint')}</p>
                <div className="grid gap-6 sm:grid-cols-2">
                    {(['client', 'server'] as const).map((errorClass) => (
                        <fieldset key={errorClass} className="flex flex-col gap-3">
                            <legend className="text-sm font-semibold text-slate-900">
                                {t(`theme.${errorClass}_errors`)}
                            </legend>
                            <p className="-mt-2 text-xs text-slate-500">{t(`theme.${errorClass}_errors_hint`)}</p>
                            {chromeParts.map((part) => (
                                <Checkbox
                                    key={part}
                                    label={t(`posts.layout.${part}`)}
                                    checked={data.error_pages[errorClass][part]}
                                    onChange={(event) => toggleChrome(errorClass, part, event.target.checked)}
                                />
                            ))}
                        </fieldset>
                    ))}
                </div>
            </Card>

            <div>
                <Button type="submit" disabled={processing}>
                    {processing ? t('common.saving') : t('theme.save')}
                </Button>
            </div>
        </form>
    );
}

Show.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
