import { Link, router, useForm, usePage } from '@inertiajs/react';
import { useState } from 'react';
import Icon from '@/components/Icon';
import type { IconName } from '@/components/Icon';
import PackageInstaller from '@/components/PackageInstaller';
import { Button, Card, Checkbox, Field, PageHeader, Textarea } from '@/components/ui';
import { useI18n } from '@/i18n';
import type { MessageKey } from '@/i18n';
import AdminLayout from '@/layouts/AdminLayout';
import { themeStyle, useThemeFonts } from '@/lib/theme';
import { cn } from '@/lib/utils';
import type { IconSet, PageChrome, SharedProps, Theme, ThemeLook } from '@/types';

interface ThemeEntry {
    theme: Theme;
    look: ThemeLook;
    active: boolean;
    customized: boolean;
}

interface Props {
    themes: ThemeEntry[];
    icon_sets: IconSet[];
    /** The plugin whose icons the admin draws with, or `null` for the built-in set. */
    icon_pack: string | null;
    can_install: boolean;
}

type ErrorClass = 'client' | 'server';

const chromeParts: (keyof PageChrome)[] = ['show_header', 'show_navigation', 'show_footer'];

/** The icons each set is shown with in the chooser: the ones an administrator sees most. */
const sampleIcons: IconName[] = [
    'dashboard',
    'posts',
    'pages',
    'media',
    'categories',
    'tags',
    'comments',
    'themes',
    'settings',
    'users',
    'plugins',
    'log-out',
];

export function themeUrl(theme: Theme): string {
    return `/admin/themes/${encodeURIComponent(theme.id)}`;
}

/** Built-in themes are named in the admin's language. A plugin's theme is named as its manifest says. */
export function useThemeName() {
    const { t } = useI18n();

    return (theme: Theme, part: 'name' | 'description'): string => {
        if (theme.plugin) {
            return part === 'name' ? theme.label : theme.description;
        }

        const key = `themes.builtin.${theme.id}.${part}` as MessageKey;
        const translated = t(key);

        return translated === key ? (part === 'name' ? theme.label : theme.description) : translated;
    };
}

export default function Index({ themes, icon_sets, icon_pack, can_install }: Props) {
    const { t, rich } = useI18n();

    useThemeFonts(themes.flatMap((entry) => entry.look.stylesheets));

    return (
        <div className="flex max-w-5xl flex-col gap-6">
            <PageHeader title={t('themes.title')} description={t('themes.intro')} />

            <div className="grid gap-4 sm:grid-cols-2">
                {themes.map((entry) => (
                    <ThemeCard key={entry.theme.id} entry={entry} />
                ))}
            </div>

            {can_install && (
                <>
                    <PackageInstaller
                        action="/admin/themes"
                        title={t('themes.install')}
                        uploadHint={t('themes.install_hint')}
                    />
                    <p className="-mt-3 text-sm text-slate-500">
                        {rich('themes.manage_in_plugins', {
                            link: (chunk) => (
                                <Link href="/admin/plugins" className="underline">
                                    {chunk}
                                </Link>
                            ),
                        })}
                    </p>
                </>
            )}

            <AppearanceForm iconSets={icon_sets} iconPack={icon_pack} />
        </div>
    );
}

function ThemeCard({ entry }: { entry: ThemeEntry }) {
    const { t } = useI18n();
    const name = useThemeName();
    const [busy, setBusy] = useState(false);
    const { theme, look, active, customized } = entry;

    const activate = () =>
        router.post(
            `${themeUrl(theme)}/activation`,
            {},
            { preserveScroll: true, onStart: () => setBusy(true), onFinish: () => setBusy(false) },
        );

    return (
        <section
            className={cn(
                'flex flex-col overflow-hidden rounded-lg border bg-white shadow-sm',
                active ? 'border-slate-900 ring-2 ring-slate-900/10' : 'border-slate-200',
            )}
        >
            <div
                data-theme={theme.id}
                style={themeStyle(look)}
                aria-hidden="true"
                className="border-b border-slate-200 bg-site-bg p-5 text-site-fg"
            >
                <h3 className="text-2xl leading-tight">{t('themes.preview_heading')}</h3>
                <p className="mt-2 text-sm text-site-muted">
                    {t('themes.preview_text')} <span className="text-accent underline">{t('themes.preview_link')}</span>
                    .
                </p>
                <div className="mt-4 flex items-center gap-2">
                    <span className="rounded-md bg-accent px-3 py-1.5 text-xs font-medium text-white">
                        {t('themes.preview_button')}
                    </span>
                    <span className="rounded-md border border-site-border bg-site-surface px-3 py-1.5 text-xs">
                        {t('themes.preview_button')}
                    </span>
                </div>
            </div>

            <div className="flex flex-1 flex-col gap-3 p-5">
                <div>
                    <h2 className="flex flex-wrap items-center gap-2 text-base font-semibold text-slate-900">
                        {name(theme, 'name')}
                        {active && (
                            <span className="inline-flex items-center gap-1 rounded-full bg-emerald-100 px-2 py-0.5 text-xs font-medium text-emerald-800">
                                <Icon name="check" className="size-3" />
                                {t('themes.active')}
                            </span>
                        )}
                        {customized && (
                            <span className="rounded-full bg-slate-100 px-2 py-0.5 text-xs font-medium text-slate-600">
                                {t('themes.customized')}
                            </span>
                        )}
                    </h2>
                    <p className="text-xs text-slate-500">
                        {theme.plugin
                            ? t('themes.from_plugin', { plugin: theme.plugin.name, version: theme.plugin.version })
                            : t('themes.built_in')}
                    </p>
                    <p className="mt-2 text-sm text-slate-600">{name(theme, 'description')}</p>
                </div>

                <div className="mt-auto flex flex-wrap gap-2">
                    {!active && (
                        <Button disabled={busy} onClick={activate}>
                            {t('themes.activate')}
                        </Button>
                    )}
                    <Link
                        href={`${themeUrl(theme)}/edit`}
                        className="inline-flex items-center gap-2 rounded-md border border-slate-300 px-3 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50"
                    >
                        <Icon name="customize" className="size-4" />
                        {t('themes.customize')}
                    </Link>
                </div>
            </div>
        </section>
    );
}

/** What surrounds every theme: the admin's icons, the footer, and the frame of error pages. */
function AppearanceForm({ iconSets, iconPack }: { iconSets: IconSet[]; iconPack: string | null }) {
    const { site } = usePage<SharedProps>().props;
    const { t } = useI18n();

    const form = useForm({
        icon_pack: iconPack,
        footer_text: site.footer_text,
        error_pages: site.error_pages,
    });
    const { data, setData, errors, processing } = form;

    const toggleChrome = (errorClass: ErrorClass, part: keyof PageChrome, shown: boolean) =>
        setData('error_pages', {
            ...data.error_pages,
            [errorClass]: { ...data.error_pages[errorClass], [part]: shown },
        });

    const submit = (event: React.FormEvent) => {
        event.preventDefault();
        form.transform((values) => ({ ...values, footer_text: values.footer_text || null }));
        form.put('/admin/appearance', { preserveScroll: true });
    };

    const choices: (IconSet | null)[] = [null, ...iconSets];

    return (
        <form onSubmit={submit} className="flex flex-col gap-6">
            <Card title={t('themes.icons')}>
                <p className="mb-4 text-sm text-slate-500">{t('themes.icons_hint')}</p>
                <div className="flex flex-col gap-3">
                    {choices.map((set) => {
                        const value = set?.plugin ?? null;

                        return (
                            <label
                                key={value ?? 'built-in'}
                                className={cn(
                                    'flex cursor-pointer gap-3 rounded-lg border p-4 transition',
                                    data.icon_pack === value
                                        ? 'border-slate-900 ring-2 ring-slate-900/10'
                                        : 'border-slate-200 hover:border-slate-400',
                                )}
                            >
                                <input
                                    type="radio"
                                    name="icon_pack"
                                    checked={data.icon_pack === value}
                                    onChange={() => setData('icon_pack', value)}
                                    className="mt-1"
                                />
                                <span className="min-w-0 flex-1">
                                    <span className="block text-sm font-semibold text-slate-900">
                                        {set ? set.label : t('themes.icons_builtin')}
                                    </span>
                                    <span className="block text-xs text-slate-500">
                                        {set
                                            ? t('themes.icons_count', { count: Object.keys(set.map).length })
                                            : t('themes.icons_builtin_hint')}
                                    </span>
                                    <span className="mt-3 flex flex-wrap gap-3 text-slate-700">
                                        {sampleIcons.map((icon) => (
                                            <Icon key={icon} name={icon} set={set} className="size-6" />
                                        ))}
                                    </span>
                                </span>
                            </label>
                        );
                    })}
                </div>
                {errors.icon_pack && <p className="mt-2 text-xs text-red-600">{errors.icon_pack}</p>}
            </Card>

            <Card title={t('themes.footer')}>
                <Field label={t('themes.footer_text')} hint={t('themes.footer_text_hint')} error={errors.footer_text}>
                    <Textarea
                        value={data.footer_text}
                        onChange={(event) => setData('footer_text', event.target.value)}
                        rows={2}
                    />
                </Field>
            </Card>

            <Card title={t('themes.error_pages')}>
                <p className="mb-4 text-sm text-slate-500">{t('themes.error_pages_hint')}</p>
                <div className="grid gap-6 sm:grid-cols-2">
                    {(['client', 'server'] as const).map((errorClass) => (
                        <fieldset key={errorClass} className="flex flex-col gap-3">
                            <legend className="text-sm font-semibold text-slate-900">
                                {t(`themes.${errorClass}_errors`)}
                            </legend>
                            <p className="-mt-2 text-xs text-slate-500">{t(`themes.${errorClass}_errors_hint`)}</p>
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
                    {processing ? t('common.saving') : t('themes.save_appearance')}
                </Button>
            </div>
        </form>
    );
}

Index.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
