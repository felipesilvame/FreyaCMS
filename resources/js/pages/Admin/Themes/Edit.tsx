import { Link, router, useForm } from '@inertiajs/react';
import type { ReactNode } from 'react';
import Icon from '@/components/Icon';
import { Button, Card, Checkbox, Input, PageHeader, Select } from '@/components/ui';
import { useI18n } from '@/i18n';
import type { MessageKey } from '@/i18n';
import AdminLayout from '@/layouts/AdminLayout';
import { lookOf, themeStyle, useThemeFonts } from '@/lib/theme';
import type { Theme, ThemeColors, ThemeDesign, ThemeFont, ThemeLayout, ThemeTypography } from '@/types';
import { themeUrl, useThemeName } from './Index';

interface Props {
    /** Not `theme`, which is the shared prop holding the look the site wears. */
    editing: Theme;
    /** Every token as the theme ships it. */
    defaults: ThemeDesign<true>;
    /** What the owner changed. Tokens left alone are `null`. */
    customization: ThemeDesign;
    fonts: ThemeFont[];
    active: boolean;
}

type Group = keyof ThemeDesign;

const colors: (keyof ThemeColors)[] = ['background', 'surface', 'border', 'text', 'muted', 'accent'];
const weights = [100, 200, 300, 400, 500, 600, 700, 800, 900];
const blogLayouts: ThemeLayout['blog'][] = ['sidebar', 'centered', 'grid'];
const readingWidths: ThemeLayout['reading_width'][] = ['normal', 'wide'];

export default function Edit({ editing: theme, defaults, customization, fonts, active }: Props) {
    const { t, rich } = useI18n();
    const name = useThemeName();
    const form = useForm<{ design: ThemeDesign }>({ design: customization });
    const design = form.data.design;
    const errors = form.errors as Record<string, string | undefined>;
    const title = name(theme, 'name');

    // Every installed font is declared up front, so choosing one shows it at once.
    useThemeFonts(fonts.flatMap((font) => (font.stylesheet ? [font.stylesheet] : [])));

    const look = lookOf(theme.id, defaults, design, fonts);

    const set = <G extends Group, K extends keyof ThemeDesign[G]>(group: G, token: K, value: ThemeDesign[G][K]) =>
        form.setData('design', { ...design, [group]: { ...design[group], [token]: value } });

    const changed = (group: Group, token: string) =>
        (design[group] as Record<string, unknown>)[token] !== null &&
        (design[group] as Record<string, unknown>)[token] !== undefined;

    const resetAll = () =>
        form.setData('design', {
            colors: cleared(design.colors),
            typography: cleared(design.typography),
            layout: cleared(design.layout),
        });

    const submit = (event: React.FormEvent) => {
        event.preventDefault();
        // A token set back to the theme's own value isn't a change, and shouldn't pin that value
        // when the theme itself is updated.
        form.transform((data) => ({
            design: {
                colors: differing(data.design.colors, defaults.colors),
                typography: differing(data.design.typography, defaults.typography),
                layout: differing(data.design.layout, defaults.layout),
            },
        }));
        form.put(themeUrl(theme), { preserveScroll: true });
    };

    const fontLabel = (font: ThemeFont) => {
        const key = `themes.edit.fonts.${font.id}` as MessageKey;
        const translated = t(key);

        return translated === key ? font.label : translated;
    };

    const token = (group: Group, name: string, label: string, control: ReactNode) => (
        <Token
            label={label}
            error={errors[`${group}.${name}`]}
            onReset={changed(group, name) ? () => set(group, name as never, null as never) : undefined}
        >
            {control}
        </Token>
    );

    const typography = look.typography;
    const headingFont = typography.heading_font ?? typography.body_font;

    return (
        <form onSubmit={submit} className="flex flex-col gap-6">
            <div>
                <Link
                    href="/admin/themes"
                    className="mb-3 inline-flex items-center gap-1.5 text-sm text-slate-500 hover:text-slate-900"
                >
                    <Icon name="back" className="size-4" />
                    {t('themes.edit.back')}
                </Link>
                <PageHeader
                    title={t('themes.edit.title', { name: title })}
                    description={t('themes.edit.intro')}
                    actions={
                        !active ? (
                            <Button variant="secondary" onClick={() => router.post(`${themeUrl(theme)}/activation`)}>
                                {t('themes.activate')}
                            </Button>
                        ) : undefined
                    }
                />
                {!active && (
                    <p className="-mt-3 flex items-center gap-2 rounded-md border border-amber-200 bg-amber-50 px-3 py-2 text-sm text-amber-900">
                        <Icon name="info" className="size-4" />
                        {t('themes.edit.not_active')}
                    </p>
                )}
            </div>

            <div className="grid gap-6 xl:grid-cols-[minmax(0,26rem)_minmax(0,1fr)]">
                <div className="flex flex-col gap-6">
                    <Card title={t('themes.edit.colors')}>
                        <div className="flex flex-col gap-4">
                            {colors.map((color) => (
                                <div key={color}>
                                    {token(
                                        'colors',
                                        color,
                                        t(`themes.edit.color.${color}`),
                                        <div className="flex items-center gap-2">
                                            <input
                                                type="color"
                                                value={look.colors[color]}
                                                onChange={(event) => set('colors', color, event.target.value)}
                                                className="h-9 w-12 shrink-0 rounded border border-slate-300"
                                                aria-label={t(`themes.edit.color.${color}`)}
                                            />
                                            <Input
                                                value={design.colors[color] ?? ''}
                                                placeholder={defaults.colors[color]}
                                                onChange={(event) => set('colors', color, event.target.value || null)}
                                                pattern="#[0-9a-fA-F]{6}"
                                                className="font-mono"
                                            />
                                        </div>,
                                    )}
                                </div>
                            ))}
                        </div>
                    </Card>

                    <Card title={t('themes.edit.typography')}>
                        <div className="flex flex-col gap-4">
                            {token(
                                'typography',
                                'body_font',
                                t('themes.edit.body_font'),
                                <Select
                                    value={typography.body_font}
                                    onChange={(event) => set('typography', 'body_font', event.target.value)}
                                >
                                    {fonts.map((font) => (
                                        <option key={font.id} value={font.id}>
                                            {fontLabel(font)}
                                        </option>
                                    ))}
                                </Select>,
                            )}
                            {token(
                                'typography',
                                'heading_font',
                                t('themes.edit.heading_font'),
                                <Select
                                    value={headingFont}
                                    onChange={(event) => set('typography', 'heading_font', event.target.value)}
                                >
                                    {fonts.map((font) => (
                                        <option key={font.id} value={font.id}>
                                            {fontLabel(font)}
                                        </option>
                                    ))}
                                </Select>,
                            )}
                            {token(
                                'typography',
                                'base_size',
                                t('themes.edit.base_size'),
                                <Range
                                    min={12}
                                    max={24}
                                    step={1}
                                    value={typography.base_size}
                                    display={t('themes.edit.pixels', { size: typography.base_size })}
                                    onChange={(value) => set('typography', 'base_size', value)}
                                />,
                            )}
                            {token(
                                'typography',
                                'line_height',
                                t('themes.edit.line_height'),
                                <Range
                                    min={1}
                                    max={2.5}
                                    step={0.05}
                                    value={typography.line_height}
                                    display={typography.line_height.toFixed(2)}
                                    onChange={(value) => set('typography', 'line_height', value)}
                                />,
                            )}
                            {token(
                                'typography',
                                'body_weight',
                                t('themes.edit.body_weight'),
                                <WeightSelect
                                    value={typography.body_weight}
                                    onChange={(value) => set('typography', 'body_weight', value)}
                                />,
                            )}
                            {token(
                                'typography',
                                'heading_scale',
                                t('themes.edit.heading_scale'),
                                <Range
                                    min={0.75}
                                    max={1.75}
                                    step={0.05}
                                    value={typography.heading_scale}
                                    display={t('themes.edit.percent', {
                                        percent: Math.round(typography.heading_scale * 100),
                                    })}
                                    onChange={(value) => set('typography', 'heading_scale', value)}
                                />,
                            )}
                            {token(
                                'typography',
                                'heading_weight',
                                t('themes.edit.heading_weight'),
                                <WeightSelect
                                    value={typography.heading_weight}
                                    onChange={(value) => set('typography', 'heading_weight', value)}
                                />,
                            )}
                            <Checkbox
                                label={t('themes.edit.heading_italic')}
                                checked={typography.heading_style === 'italic'}
                                onChange={(event) =>
                                    set('typography', 'heading_style', event.target.checked ? 'italic' : 'normal')
                                }
                            />
                            <Checkbox
                                label={t('themes.edit.heading_uppercase')}
                                checked={typography.heading_transform === 'uppercase'}
                                onChange={(event) =>
                                    set('typography', 'heading_transform', event.target.checked ? 'uppercase' : 'none')
                                }
                            />
                        </div>
                    </Card>

                    <Card title={t('themes.edit.layout')}>
                        <div className="flex flex-col gap-4">
                            {token(
                                'layout',
                                'blog',
                                t('themes.edit.blog_layout'),
                                <Select
                                    value={look.layout.blog}
                                    onChange={(event) =>
                                        set('layout', 'blog', event.target.value as ThemeLayout['blog'])
                                    }
                                >
                                    {blogLayouts.map((layout) => (
                                        <option key={layout} value={layout}>
                                            {t(`themes.edit.blog_layouts.${layout}`)}
                                        </option>
                                    ))}
                                </Select>,
                            )}
                            {token(
                                'layout',
                                'reading_width',
                                t('themes.edit.reading_width'),
                                <Select
                                    value={look.layout.reading_width}
                                    onChange={(event) =>
                                        set(
                                            'layout',
                                            'reading_width',
                                            event.target.value as ThemeLayout['reading_width'],
                                        )
                                    }
                                >
                                    {readingWidths.map((width) => (
                                        <option key={width} value={width}>
                                            {t(`themes.edit.reading_widths.${width}`)}
                                        </option>
                                    ))}
                                </Select>,
                            )}
                        </div>
                    </Card>

                    {errors.design && <p className="text-sm text-red-600">{errors.design}</p>}

                    <div className="flex flex-wrap gap-2">
                        <Button type="submit" disabled={form.processing}>
                            {form.processing ? t('common.saving') : t('themes.edit.save')}
                        </Button>
                        <Button variant="ghost" onClick={resetAll}>
                            {t('themes.edit.reset_all')}
                        </Button>
                    </div>
                </div>

                <div className="xl:sticky xl:top-20 xl:self-start">
                    <Card title={t('themes.edit.preview')} className="overflow-hidden">
                        <div
                            data-theme={theme.id}
                            style={themeStyle(look)}
                            className="-m-5 bg-site-bg text-site-fg"
                            aria-hidden="true"
                        >
                            <div className="flex items-center justify-between border-b border-site-border px-6 py-4">
                                <span className="font-(family-name:--site-font-heading) text-xl font-semibold tracking-tight">
                                    {title}
                                </span>
                                <span className="flex gap-4 text-sm font-medium">
                                    <span>{t('admin.nav.posts')}</span>
                                    <span className="text-site-muted">{t('admin.nav.pages')}</span>
                                </span>
                            </div>
                            <div className="px-6 py-8">
                                <h1 className="text-4xl leading-tight tracking-tight">
                                    {t('themes.edit.sample_title')}
                                </h1>
                                <p className="mt-3 text-sm text-site-muted">{t('themes.edit.sample_meta')}</p>
                                <div className="prose-blocks mt-6">
                                    <p>
                                        {rich('themes.edit.sample_lead', {
                                            link: (chunk) => <a href="#preview">{chunk}</a>,
                                        })}
                                    </p>
                                    <h2>{t('themes.edit.sample_heading')}</h2>
                                    <p>{t('themes.edit.sample_text')}</p>
                                    <blockquote>{t('themes.edit.sample_quote')}</blockquote>
                                </div>
                                <div className="mt-6 flex flex-wrap items-center gap-3">
                                    <span className="rounded-md bg-accent px-4 py-2 text-sm font-medium text-white">
                                        {t('themes.edit.sample_button')}
                                    </span>
                                    <span className="rounded-md border border-site-border bg-site-surface px-4 py-2 text-sm">
                                        {t('themes.edit.sample_button')}
                                    </span>
                                </div>
                            </div>
                        </div>
                    </Card>
                </div>
            </div>
        </form>
    );
}

/** One option of the theme, with the way back to the theme's own value once it was changed. */
function Token({
    label,
    error,
    onReset,
    children,
}: {
    label: string;
    error?: string;
    onReset?: () => void;
    children: ReactNode;
}) {
    const { t } = useI18n();

    return (
        <div className="flex flex-col gap-1.5">
            <div className="flex items-center justify-between gap-2">
                <span className="text-sm font-medium text-slate-700">{label}</span>
                {onReset && (
                    <button
                        type="button"
                        onClick={onReset}
                        className="text-xs text-slate-500 underline hover:text-slate-900"
                        aria-label={t('themes.edit.reset_label', { name: label })}
                    >
                        {t('themes.edit.reset')}
                    </button>
                )}
            </div>
            {children}
            {error && <span className="text-xs text-red-600">{error}</span>}
        </div>
    );
}

function Range({
    min,
    max,
    step,
    value,
    display,
    onChange,
}: {
    min: number;
    max: number;
    step: number;
    value: number;
    display: string;
    onChange: (value: number) => void;
}) {
    return (
        <div className="flex items-center gap-3">
            <input
                type="range"
                min={min}
                max={max}
                step={step}
                value={value}
                // Steps of 0.05 pick up binary noise (1.1500000000000001), which would never equal the theme's own value.
                onChange={(event) => onChange(Math.round(Number(event.target.value) * 100) / 100)}
                className="w-full accent-slate-900"
            />
            <span className="w-14 shrink-0 text-right text-sm text-slate-600 tabular-nums">{display}</span>
        </div>
    );
}

function WeightSelect({ value, onChange }: { value: number; onChange: (value: number) => void }) {
    const { t } = useI18n();

    return (
        <Select value={value} onChange={(event) => onChange(Number(event.target.value))}>
            {weights.map((weight) => (
                <option key={weight} value={weight}>
                    {weight} · {t(`themes.edit.weights.w${weight}` as MessageKey)}
                </option>
            ))}
        </Select>
    );
}

function cleared<T extends object>(tokens: T): T {
    return Object.fromEntries(Object.keys(tokens).map((token) => [token, null])) as T;
}

/** The tokens whose value isn't the theme's own. The rest become `null`: follow the theme. */
function differing<T extends ThemeColors | ThemeTypography | ThemeLayout>(
    changes: { [K in keyof T]: T[K] | null },
    defaults: T,
): { [K in keyof T]: T[K] | null } {
    const kept = Object.entries(changes).map(([token, value]) => [
        token,
        value === defaults[token as keyof T] ? null : value,
    ]);

    return Object.fromEntries(kept) as { [K in keyof T]: T[K] | null };
}

Edit.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
