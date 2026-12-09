import { Link, router, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';
import { useEffect, useState } from 'react';
import { MediaPicker } from '@/components/MediaLibrary';
import Icon from '@/components/Icon';
import { Button, Card, Checkbox, EmptyState, Field, Input, PageHeader, Select, Textarea } from '@/components/ui';
import { useI18n } from '@/i18n';
import AdminLayout from '@/layouts/AdminLayout';
import { cn, mediaUrl } from '@/lib/utils';
import type {
    Screen,
    ScreenAction,
    ScreenCell,
    ScreenChart,
    ScreenComponent,
    ScreenField,
    ScreenFilter,
    ScreenForm,
    ScreenTable,
    ScreenTone,
    ScreenValues,
} from '@/types';

interface Props {
    plugin: { slug: string; name: string; version: string; admin: string };
    screen: Screen;
}

type VisitData = NonNullable<Parameters<typeof router.visit>[1]>['data'];
type Errors = Record<string, string>;

const buttonBase =
    'inline-flex items-center justify-center gap-2 rounded-md text-sm font-medium transition disabled:cursor-not-allowed disabled:opacity-60';

const buttonTones: Record<NonNullable<ScreenAction['tone']>, string> = {
    primary: 'bg-slate-900 text-white hover:bg-slate-700',
    secondary: 'border border-slate-300 bg-white text-slate-800 hover:bg-slate-50',
    danger: 'border border-red-200 bg-white text-red-700 hover:bg-red-50',
};

const badgeTones: Record<ScreenTone, string> = {
    neutral: 'bg-slate-100 text-slate-700',
    success: 'bg-emerald-100 text-emerald-800',
    warning: 'bg-amber-100 text-amber-800',
    danger: 'bg-red-100 text-red-800',
    info: 'bg-sky-100 text-sky-800',
};

const noticeTones: Record<'info' | 'success' | 'warning' | 'danger', string> = {
    info: 'border-sky-200 bg-sky-50 text-sky-900',
    success: 'border-emerald-200 bg-emerald-50 text-emerald-900',
    warning: 'border-amber-300 bg-amber-50 text-amber-900',
    danger: 'border-red-200 bg-red-50 text-red-800',
};

const statTones: Record<'good' | 'bad' | 'neutral', string> = {
    good: 'text-emerald-700',
    bad: 'text-red-700',
    neutral: 'text-slate-900',
};

/** One of a plugin's own admin screens. The plugin describes it as data, and these components draw it. */
export default function ScreenPage({ plugin, screen }: Props) {
    return (
        <>
            {screen.back && (
                <Link
                    href={screen.back.href}
                    className="mb-3 inline-flex items-center gap-1.5 text-sm text-slate-600 hover:underline"
                >
                    <Icon name="back" className="size-4" />
                    {screen.back.label}
                </Link>
            )}

            <PageHeader
                title={screen.title || plugin.name}
                description={screen.subtitle}
                actions={
                    screen.actions?.length ? (
                        <>
                            {screen.actions.map((action, index) => (
                                <ActionButton key={`${action.label}-${index}`} action={action} />
                            ))}
                        </>
                    ) : undefined
                }
            />

            {screen.tabs && screen.tabs.length > 0 && (
                <nav className="mb-6 flex flex-wrap gap-1 border-b border-slate-200 text-sm">
                    {screen.tabs.map((tab) => (
                        <Link
                            key={tab.href}
                            href={tab.href}
                            aria-current={tab.active ? 'page' : undefined}
                            className={cn(
                                '-mb-px border-b-2 px-3 py-2 font-medium',
                                tab.active
                                    ? 'border-slate-900 text-slate-900'
                                    : 'border-transparent text-slate-500 hover:text-slate-900',
                            )}
                        >
                            {tab.label}
                        </Link>
                    ))}
                </nav>
            )}

            <View components={screen.view ?? []} />
        </>
    );
}

ScreenPage.layout = (page: ReactNode) => <AdminLayout>{page}</AdminLayout>;

function View({ components }: { components: ScreenComponent[] }) {
    return (
        <div className="flex flex-col gap-6">
            {components.map((component, index) => (
                <Component key={index} component={component} />
            ))}
        </div>
    );
}

function Component({ component }: { component: ScreenComponent }) {
    switch (component.type) {
        case 'notice':
            return (
                <div
                    role={component.tone === 'danger' ? 'alert' : 'status'}
                    className={cn('rounded-lg border px-4 py-3 text-sm', noticeTones[component.tone ?? 'info'])}
                >
                    {component.title && <p className="font-medium">{component.title}</p>}
                    <p className="whitespace-pre-line">{component.text}</p>
                </div>
            );
        case 'stats':
            return (
                <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
                    {component.items.map((item, index) => {
                        const tile = (
                            <>
                                <p className="text-xs font-medium text-slate-500 uppercase">{item.label}</p>
                                <p className={cn('mt-1 text-2xl font-semibold', statTones[item.tone ?? 'neutral'])}>
                                    {item.value}
                                </p>
                                {item.hint && <p className="mt-1 text-xs text-slate-500">{item.hint}</p>}
                            </>
                        );
                        const className = 'rounded-lg border border-slate-200 bg-white p-4 shadow-sm';

                        return item.href ? (
                            <Link
                                key={index}
                                href={item.href}
                                className={cn(className, 'transition hover:border-slate-400')}
                            >
                                {tile}
                            </Link>
                        ) : (
                            <div key={index} className={className}>
                                {tile}
                            </div>
                        );
                    })}
                </div>
            );
        case 'chart':
            return (
                <Card title={component.title}>
                    <Chart chart={component} />
                </Card>
            );
        case 'table':
            return <TableView table={component} />;
        case 'form':
            // New values from the server start the form over; the same values keep what was typed.
            return <FormView key={JSON.stringify([component.action, component.values])} form={component} />;
        case 'details':
            return (
                <Card title={component.title}>
                    <dl className="grid grid-cols-1 gap-x-6 gap-y-3 text-sm sm:grid-cols-[minmax(8rem,auto)_1fr]">
                        {component.items.map((item, index) => (
                            <div key={index} className="contents">
                                <dt className="text-slate-500">{item.label}</dt>
                                <dd className="min-w-0 text-slate-900">
                                    <Cell value={item.value} />
                                </dd>
                            </div>
                        ))}
                    </dl>
                </Card>
            );
        case 'html':
            return (
                <Card title={component.title}>
                    {/* The server sanitized this markup before sending it. */}
                    <div
                        className="rich-text text-sm text-slate-800"
                        dangerouslySetInnerHTML={{ __html: component.html }}
                    />
                </Card>
            );
        case 'actions':
            return (
                <div className="flex flex-wrap gap-2">
                    {component.items.map((action, index) => (
                        <ActionButton key={`${action.label}-${index}`} action={action} />
                    ))}
                </div>
            );
        case 'columns':
            return (
                <div
                    className={cn(
                        'grid gap-6',
                        component.columns.length >= 3
                            ? 'lg:grid-cols-3'
                            : component.columns.length === 2 && 'lg:grid-cols-2',
                    )}
                >
                    {component.columns.map((column, index) => (
                        <div key={index} className="min-w-0">
                            <View components={column} />
                        </div>
                    ))}
                </div>
            );
        case 'card':
            return (
                <Card title={component.title}>
                    <View components={component.view} />
                </Card>
            );
        default:
            return null;
    }
}

function ActionButton({ action, small }: { action: ScreenAction; small?: boolean }) {
    const [busy, setBusy] = useState(false);
    const className = cn(
        buttonBase,
        buttonTones[action.tone ?? 'secondary'],
        small ? 'px-2 py-1 text-xs' : 'px-3 py-2',
    );

    if (action.href && !action.action) {
        return action.external ? (
            <a href={action.href} target="_blank" rel="noopener noreferrer" className={className}>
                {action.label} ↗
            </a>
        ) : (
            <Link href={action.href} className={className}>
                {action.label}
            </Link>
        );
    }

    const target = action.action;
    if (!target) {
        return null;
    }

    const submit = () => {
        if (action.confirm && !window.confirm(action.confirm)) {
            return;
        }

        router.visit(target, {
            method: action.method ?? 'post',
            data: (action.data ?? {}) as VisitData,
            preserveScroll: true,
            onStart: () => setBusy(true),
            onFinish: () => setBusy(false),
        });
    };

    return (
        <button type="button" className={className} disabled={busy} onClick={submit}>
            {action.label}
        </button>
    );
}

function Cell({ value }: { value: ScreenCell | undefined }) {
    if (value === null || value === undefined || value === '') {
        return <span className="text-slate-400">—</span>;
    }
    if (typeof value !== 'object') {
        return <>{value}</>;
    }

    const text = value.tone ? (
        <span
            className={cn(
                'inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium',
                badgeTones[value.tone] ?? badgeTones.neutral,
            )}
        >
            {value.text}
        </span>
    ) : (
        value.text
    );

    return (
        <span className="inline-flex max-w-full items-center gap-3 align-middle">
            {value.image && (
                <img
                    src={value.image}
                    alt=""
                    loading="lazy"
                    className="size-10 shrink-0 rounded border border-slate-200 bg-slate-50 object-cover"
                />
            )}
            <span className="min-w-0">
                {value.href ? (
                    <Link href={value.href} className="font-medium text-slate-900 hover:underline">
                        {text}
                    </Link>
                ) : (
                    text
                )}
                {value.hint && <span className="block text-xs text-slate-500">{value.hint}</span>}
            </span>
        </span>
    );
}

function Chart({ chart }: { chart: ScreenChart }) {
    const { t } = useI18n();
    const points = chart.points ?? [];
    const shown = (point: ScreenChart['points'][number]) => point.display ?? String(point.value);

    if (points.length === 0) {
        return <p className="text-sm text-slate-500">{t('screen.no_data')}</p>;
    }

    const highest = Math.max(...points.map((point) => point.value), 0) || 1;
    // With many points, every label would overlap its neighbours, so only some are written out.
    const every = Math.ceil(points.length / 12);
    const summary = points.map((point) => `${point.label}: ${shown(point)}`).join(', ');

    const labels = (
        <div className="mt-2 flex gap-1 text-[11px] text-slate-500" aria-hidden="true">
            {points.map((point, index) => (
                <span key={index} className="min-w-0 flex-1 truncate text-center">
                    {index % every === 0 ? point.label : ''}
                </span>
            ))}
        </div>
    );

    if (chart.kind === 'line') {
        const step = points.length > 1 ? 100 / (points.length - 1) : 0;
        const line = points
            .map(
                (point, index) =>
                    `${(index * step).toFixed(2)},${(40 - (Math.max(point.value, 0) / highest) * 38).toFixed(2)}`,
            )
            .join(' ');

        return (
            <div role="img" aria-label={summary}>
                <svg viewBox="0 0 100 40" preserveAspectRatio="none" className="h-40 w-full overflow-visible">
                    <line
                        x1="0"
                        y1="40"
                        x2="100"
                        y2="40"
                        stroke="#e2e8f0"
                        strokeWidth="1"
                        vectorEffect="non-scaling-stroke"
                    />
                    <polyline
                        points={points.length > 1 ? line : `0,${line.split(',')[1]} 100,${line.split(',')[1]}`}
                        fill="none"
                        stroke="#0f172a"
                        strokeWidth="2"
                        strokeLinejoin="round"
                        vectorEffect="non-scaling-stroke"
                    />
                </svg>
                <div className="mt-2 flex justify-between gap-1 text-[11px] text-slate-500" aria-hidden="true">
                    {points.map((point, index) => (
                        <span key={index} className="min-w-0 truncate" title={`${point.label}: ${shown(point)}`}>
                            {index % every === 0 || index === points.length - 1 ? point.label : ''}
                        </span>
                    ))}
                </div>
            </div>
        );
    }

    return (
        <div role="img" aria-label={summary}>
            <div className="flex h-40 items-end gap-1 border-b border-slate-200">
                {points.map((point, index) => (
                    <div
                        key={index}
                        title={`${point.label}: ${shown(point)}`}
                        className="min-w-0 flex-1 rounded-t bg-slate-800 transition hover:bg-slate-600"
                        style={{
                            height: `${Math.max((Math.max(point.value, 0) / highest) * 100, point.value > 0 ? 2 : 0)}%`,
                        }}
                    />
                ))}
            </div>
            {labels}
        </div>
    );
}

/** The current address with some query values replaced. An empty value removes its name. */
function useQuery() {
    const { url } = usePage();
    const [path, search = ''] = url.split('?');

    const visit = (changes: Record<string, string>) => {
        const query = Object.fromEntries(new URLSearchParams(search));

        for (const [name, value] of Object.entries(changes)) {
            if (value === '') {
                delete query[name];
            } else {
                query[name] = value;
            }
        }

        router.get(path, query, { preserveState: true, preserveScroll: true, replace: true });
    };

    return visit;
}

function SearchFilter({ filter, onChange }: { filter: ScreenFilter; onChange: (value: string) => void }) {
    const [text, setText] = useState(filter.value ?? '');

    useEffect(() => {
        if (text === (filter.value ?? '')) {
            return;
        }

        const timer = window.setTimeout(() => onChange(text), 400);

        return () => window.clearTimeout(timer);
        // Only typing starts the timer; `onChange` changes identity on every render.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [text]);

    return (
        <Input
            type="search"
            aria-label={filter.label}
            placeholder={filter.label}
            value={text}
            onChange={(event) => setText(event.target.value)}
            onKeyDown={(event) => {
                if (event.key === 'Enter') {
                    event.preventDefault();
                    onChange(text);
                }
            }}
            className="w-56"
        />
    );
}

function TableView({ table }: { table: ScreenTable }) {
    const { t } = useI18n();
    const visit = useQuery();
    const filters = table.filters ?? [];
    const actions = table.actions ?? [];
    const hasRowActions = table.rows.some((row) => row.actions && row.actions.length > 0);
    const pagination = table.pagination;

    return (
        <section className="flex flex-col gap-3">
            {(table.title || actions.length > 0 || filters.length > 0) && (
                <div className="flex flex-wrap items-center justify-between gap-3">
                    <div className="flex flex-wrap items-center gap-3">
                        {table.title && <h2 className="text-sm font-semibold text-slate-800">{table.title}</h2>}
                        {filters.map((filter) =>
                            filter.kind === 'select' ? (
                                <Select
                                    key={filter.name}
                                    aria-label={filter.label}
                                    value={filter.value ?? ''}
                                    onChange={(event) => visit({ [filter.name]: event.target.value, page: '' })}
                                    className="w-auto"
                                >
                                    {(filter.options ?? []).map((option) => (
                                        <option key={option.value} value={option.value}>
                                            {option.label}
                                        </option>
                                    ))}
                                </Select>
                            ) : (
                                <SearchFilter
                                    key={filter.name}
                                    filter={filter}
                                    onChange={(value) => visit({ [filter.name]: value, page: '' })}
                                />
                            ),
                        )}
                    </div>
                    {actions.length > 0 && (
                        <div className="flex flex-wrap gap-2">
                            {actions.map((action, index) => (
                                <ActionButton key={`${action.label}-${index}`} action={action} />
                            ))}
                        </div>
                    )}
                </div>
            )}

            {table.rows.length === 0 ? (
                <EmptyState title={table.empty ?? t('screen.empty')} />
            ) : (
                <div className="overflow-x-auto rounded-lg border border-slate-200 bg-white shadow-sm">
                    <table className="w-full text-left text-sm">
                        <thead className="bg-slate-50 text-xs text-slate-500 uppercase">
                            <tr>
                                {table.columns.map((column) => (
                                    <th
                                        key={column.key}
                                        scope="col"
                                        className={cn(
                                            'px-4 py-2.5 font-medium',
                                            column.align === 'right' && 'text-right',
                                        )}
                                    >
                                        {column.label}
                                    </th>
                                ))}
                                {hasRowActions && <th className="px-4 py-2.5" />}
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100">
                            {table.rows.map((row) => (
                                <tr key={row.id} className="hover:bg-slate-50">
                                    {table.columns.map((column) => (
                                        <td
                                            key={column.key}
                                            className={cn(
                                                'px-4 py-3 text-slate-700',
                                                column.align === 'right' && 'text-right tabular-nums',
                                            )}
                                        >
                                            <Cell value={row.cells[column.key]} />
                                        </td>
                                    ))}
                                    {hasRowActions && (
                                        <td className="px-4 py-3">
                                            <div className="flex justify-end gap-1.5 whitespace-nowrap">
                                                {(row.actions ?? []).map((action, index) => (
                                                    <ActionButton
                                                        key={`${action.label}-${index}`}
                                                        action={action}
                                                        small
                                                    />
                                                ))}
                                            </div>
                                        </td>
                                    )}
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            )}

            {pagination && pagination.pages > 1 && (
                <nav
                    aria-label={t('pagination.label')}
                    className="flex flex-wrap items-center justify-between gap-3 text-sm"
                >
                    <p className="text-slate-500">
                        {t('screen.page_of', {
                            page: pagination.page,
                            pages: pagination.pages,
                            total: pagination.total,
                        })}
                    </p>
                    <div className="flex gap-1">
                        <Button
                            variant="secondary"
                            disabled={pagination.page <= 1}
                            onClick={() => visit({ page: String(pagination.page - 1) })}
                        >
                            « {t('pagination.previous')}
                        </Button>
                        <Button
                            variant="secondary"
                            disabled={pagination.page >= pagination.pages}
                            onClick={() => visit({ page: String(pagination.page + 1) })}
                        >
                            {t('pagination.next')} »
                        </Button>
                    </div>
                </nav>
            )}
        </section>
    );
}

function blankValue(field: ScreenField): unknown {
    switch (field.kind) {
        case 'number':
            return 0;
        case 'toggle':
            return false;
        case 'checkboxes':
        case 'images':
        case 'rows':
            return [];
        case 'select':
            return field.options?.[0]?.value ?? '';
        default:
            return '';
    }
}

function blankRow(fields: ScreenField[]): ScreenValues {
    return Object.fromEntries(
        fields.filter((field) => field.kind !== 'heading').map((field) => [field.name, blankValue(field)]),
    );
}

/** Every key an error for these fields could have: `sku`, and `variants.0.sku` for a row. */
function isKnownError(key: string, fields: ScreenField[]): boolean {
    return fields.some((field) => key === field.name || (field.kind === 'rows' && key.startsWith(`${field.name}.`)));
}

function FormView({ form }: { form: ScreenForm }) {
    const { t } = useI18n();
    const [values, setValues] = useState<ScreenValues>(form.values ?? {});
    const [errors, setErrors] = useState<Errors>({});
    const [processing, setProcessing] = useState(false);
    const [saves, setSaves] = useState(0);
    const others = Object.entries(errors).filter(([key]) => !isKnownError(key, form.fields));

    // A saved form shows what the server now holds, so an "add" form that stays on the page is emptied.
    useEffect(() => {
        if (saves > 0) {
            setValues(form.values ?? {});
        }
        // Only a finished save resets the form; `form.values` is a new object on every visit.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [saves]);

    const submit = (event: React.FormEvent) => {
        event.preventDefault();

        router.visit(form.action, {
            method: form.method ?? 'post',
            data: values as VisitData,
            preserveScroll: true,
            onStart: () => {
                setProcessing(true);
                setErrors({});
            },
            onFinish: () => setProcessing(false),
            onError: (failed) => setErrors(failed),
            onSuccess: () => setSaves((count) => count + 1),
        });
    };

    return (
        <Card title={form.title}>
            <form onSubmit={submit} className="flex flex-col gap-4">
                {form.description && <p className="text-sm text-slate-600">{form.description}</p>}

                {others.length > 0 && (
                    <ul
                        role="alert"
                        className="rounded-md border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-800"
                    >
                        {others.map(([key, message]) => (
                            <li key={key}>{message}</li>
                        ))}
                    </ul>
                )}

                <FieldGrid
                    fields={form.fields}
                    values={values}
                    onChange={setValues}
                    errors={errors}
                    prefix=""
                    columns={form.columns ?? 1}
                />

                <div className="flex flex-wrap items-center justify-between gap-2">
                    <Button type="submit" disabled={processing}>
                        {processing ? t('common.saving') : (form.submit ?? t('common.save'))}
                    </Button>
                    {form.danger && <ActionButton action={{ tone: 'danger', ...form.danger }} />}
                </div>
            </form>
        </Card>
    );
}

function FieldGrid({
    fields,
    values,
    onChange,
    errors,
    prefix,
    columns,
}: {
    fields: ScreenField[];
    values: ScreenValues;
    onChange: (values: ScreenValues) => void;
    errors: Errors;
    prefix: string;
    columns: number;
}) {
    return (
        <div
            className={cn(
                'grid gap-4',
                columns === 2 && 'md:grid-cols-2',
                columns >= 3 && 'sm:grid-cols-2 lg:grid-cols-4',
            )}
        >
            {fields.map((field) => {
                if (field.kind === 'hidden') {
                    return null;
                }

                const wide = field.span === 2 || ['heading', 'rows', 'textarea', 'images', 'file'].includes(field.kind);

                return (
                    <div key={field.name} className={cn('min-w-0', wide && 'col-span-full')}>
                        <FieldInput
                            field={field}
                            value={values[field.name]}
                            onChange={(value) => onChange({ ...values, [field.name]: value })}
                            errors={errors}
                            path={`${prefix}${field.name}`}
                        />
                    </div>
                );
            })}
        </div>
    );
}

const text = (value: unknown) => (typeof value === 'string' ? value : typeof value === 'number' ? String(value) : '');

const strings = (value: unknown) =>
    Array.isArray(value) ? value.filter((item): item is string => typeof item === 'string') : [];

function FieldInput({
    field,
    value,
    onChange,
    errors,
    path,
}: {
    field: ScreenField;
    value: unknown;
    onChange: (value: unknown) => void;
    errors: Errors;
    path: string;
}) {
    const { t } = useI18n();
    const [picking, setPicking] = useState(false);
    const [tooLarge, setTooLarge] = useState(false);
    const error = errors[path];
    const label = field.required ? `${field.label} *` : field.label;

    switch (field.kind) {
        case 'heading':
            return (
                <div className="border-b border-slate-200 pt-2 pb-1">
                    <h3 className="text-sm font-semibold text-slate-800">{field.label}</h3>
                    {field.help && <p className="text-xs text-slate-500">{field.help}</p>}
                </div>
            );
        case 'hidden':
            return null;
        case 'textarea':
            return (
                <Field label={label} hint={field.help} error={error}>
                    <Textarea
                        value={text(value)}
                        onChange={(event) => onChange(event.target.value)}
                        placeholder={field.placeholder}
                        required={field.required}
                        rows={4}
                    />
                </Field>
            );
        case 'number':
            return (
                <Field label={label} hint={field.help} error={error}>
                    <Input
                        type="number"
                        value={typeof value === 'number' ? value : ''}
                        onChange={(event) => onChange(event.target.value === '' ? null : Number(event.target.value))}
                        placeholder={field.placeholder}
                        required={field.required}
                        min={field.min}
                        max={field.max}
                        step={field.step}
                    />
                </Field>
            );
        case 'select':
            return (
                <Field label={label} hint={field.help} error={error}>
                    <Select
                        value={text(value)}
                        onChange={(event) => onChange(event.target.value)}
                        required={field.required}
                    >
                        {(field.options ?? []).map((option) => (
                            <option key={option.value} value={option.value}>
                                {option.label}
                            </option>
                        ))}
                    </Select>
                </Field>
            );
        case 'toggle':
            return (
                <div className="flex flex-col gap-1">
                    <Checkbox
                        label={field.label}
                        description={field.help}
                        checked={value === true}
                        onChange={(event) => onChange(event.target.checked)}
                    />
                    {error && <span className="text-xs text-red-600">{error}</span>}
                </div>
            );
        case 'checkboxes': {
            const chosen = strings(value);

            return (
                <fieldset className="flex flex-col gap-2">
                    <legend className="mb-1.5 text-sm font-medium text-slate-700">{label}</legend>
                    {(field.options ?? []).map((option) => (
                        <Checkbox
                            key={option.value}
                            label={option.label}
                            checked={chosen.includes(option.value)}
                            onChange={(event) =>
                                onChange(
                                    event.target.checked
                                        ? [...chosen, option.value]
                                        : chosen.filter((item) => item !== option.value),
                                )
                            }
                        />
                    ))}
                    {field.help && !error && <span className="text-xs text-slate-500">{field.help}</span>}
                    {error && <span className="text-xs text-red-600">{error}</span>}
                </fieldset>
            );
        }
        case 'image':
        case 'images': {
            const many = field.kind === 'images';
            const images = many ? strings(value) : text(value) ? [text(value)] : [];

            return (
                <div className="flex flex-col gap-1.5">
                    <span className="text-sm font-medium text-slate-700">{label}</span>
                    {images.length > 0 && (
                        <ul className="flex flex-wrap gap-2">
                            {images.map((url, index) => (
                                <li key={`${url}-${index}`} className="relative">
                                    <img
                                        src={url}
                                        alt=""
                                        className="size-20 rounded border border-slate-200 bg-slate-50 object-cover"
                                    />
                                    <button
                                        type="button"
                                        onClick={() => onChange(many ? images.filter((_, i) => i !== index) : '')}
                                        className="absolute -top-1.5 -right-1.5 flex size-5 items-center justify-center rounded-full bg-slate-900 text-xs text-white hover:bg-red-600"
                                        aria-label={t('screen.remove_image')}
                                    >
                                        ✕
                                    </button>
                                </li>
                            ))}
                        </ul>
                    )}
                    <div>
                        <Button variant="secondary" className="px-2 py-1 text-xs" onClick={() => setPicking(true)}>
                            {many
                                ? t('screen.add_image')
                                : images.length > 0
                                  ? t('common.replace')
                                  : t('common.choose_image')}
                        </Button>
                    </div>
                    {field.help && !error && <span className="text-xs text-slate-500">{field.help}</span>}
                    {error && <span className="text-xs text-red-600">{error}</span>}
                    {picking && (
                        <MediaPicker
                            kind="image"
                            onPick={(media) => {
                                onChange(many ? [...images, mediaUrl(media)] : mediaUrl(media));
                                setPicking(false);
                            }}
                            onClose={() => setPicking(false)}
                        />
                    )}
                </div>
            );
        }
        case 'rows': {
            const inner = field.fields ?? [];
            const rows = Array.isArray(value)
                ? value.filter(
                      (row): row is ScreenValues => typeof row === 'object' && row !== null && !Array.isArray(row),
                  )
                : [];

            return (
                <div className="flex flex-col gap-2">
                    <span className="text-sm font-medium text-slate-700">{label}</span>
                    {field.help && <span className="text-xs text-slate-500">{field.help}</span>}
                    {rows.map((row, index) => (
                        <div key={index} className="flex items-start gap-2 rounded-md border border-slate-200 p-3">
                            <div className="min-w-0 flex-1">
                                <FieldGrid
                                    fields={inner}
                                    values={row}
                                    onChange={(next) =>
                                        onChange(rows.map((current, i) => (i === index ? next : current)))
                                    }
                                    errors={errors}
                                    prefix={`${path}.${index}.`}
                                    columns={Math.min(inner.filter((sub) => sub.kind !== 'hidden').length, 4)}
                                />
                            </div>
                            <button
                                type="button"
                                onClick={() => onChange(rows.filter((_, i) => i !== index))}
                                className="shrink-0 rounded p-1 text-slate-400 hover:bg-red-50 hover:text-red-600"
                                aria-label={t('screen.remove_row', { number: index + 1 })}
                            >
                                ✕
                            </button>
                        </div>
                    ))}
                    {error && <span className="text-xs text-red-600">{error}</span>}
                    <Button
                        variant="secondary"
                        className="self-start px-2 py-1 text-xs"
                        onClick={() => onChange([...rows, blankRow(inner)])}
                    >
                        + {field.add_label ?? t('screen.add_row')}
                    </Button>
                </div>
            );
        }
        // The file is read here and sent as text, so a plugin gets its contents like any other field.
        case 'file': {
            const limit = field.max_kb ?? 1024;
            const read = async (input: HTMLInputElement) => {
                const file = input.files?.[0];
                const fits = !file || file.size <= limit * 1024;

                setTooLarge(!fits);
                if (!fits) {
                    input.value = '';
                }
                onChange(file && fits ? await file.text() : '');
            };

            return (
                <Field
                    label={label}
                    hint={field.help}
                    error={tooLarge ? t('screen.file_too_large', { size: limit }) : error}
                >
                    <input
                        type="file"
                        accept={field.accept}
                        required={field.required && text(value) === ''}
                        onChange={(event) => void read(event.currentTarget)}
                        className="block w-full text-sm text-slate-700 file:mr-3 file:rounded-md file:border-0 file:bg-slate-100 file:px-3 file:py-2 file:text-sm file:font-medium file:text-slate-700 hover:file:bg-slate-200"
                    />
                </Field>
            );
        }
        default: {
            const types = { email: 'email', url: 'url', date: 'date', datetime: 'datetime-local' } as const;
            const type = field.kind in types ? types[field.kind as keyof typeof types] : 'text';

            return (
                <Field label={label} hint={field.help} error={error}>
                    <Input
                        type={type}
                        inputMode={field.kind === 'money' ? 'decimal' : undefined}
                        value={text(value)}
                        onChange={(event) => onChange(event.target.value)}
                        placeholder={field.placeholder ?? (field.kind === 'money' ? '0.00' : undefined)}
                        required={field.required}
                    />
                </Field>
            );
        }
    }
}
