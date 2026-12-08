import { useState } from 'react';
import RichText from '@/components/editor/RichText';
import { MediaPicker } from '@/components/MediaLibrary';
import { Button, Checkbox, Field, Input, Select, Textarea } from '@/components/ui';
import { useI18n } from '@/i18n';
import { mediaUrl } from '@/lib/utils';
import type { PluginField, PluginImage, PluginItem, PluginValue, PluginValues } from '@/types';

const text = (value: PluginValue | undefined) =>
    typeof value === 'string' ? value : typeof value === 'number' ? String(value) : '';

/** A form drawn from the fields a plugin declares in its manifest, for block data and plugin settings alike. */
export default function PluginFields({
    fields,
    values,
    onChange,
    errors = {},
}: {
    fields: PluginField[];
    values: PluginValues;
    onChange: (values: PluginValues) => void;
    errors?: Record<string, string>;
}) {
    return (
        <div className="flex flex-col gap-3">
            {fields.map((field) => (
                <PluginFieldInput
                    key={field.name}
                    field={field}
                    value={values[field.name]}
                    onChange={(value) => onChange({ ...values, [field.name]: value })}
                    error={errors[field.name]}
                />
            ))}
        </div>
    );
}

function PluginFieldInput({
    field,
    value,
    onChange,
    error,
}: {
    field: PluginField;
    value: PluginValue | undefined;
    onChange: (value: PluginValue) => void;
    error?: string;
}) {
    const { t } = useI18n();
    const [picking, setPicking] = useState(false);
    const label = field.label || field.name;
    const hint = field.help || undefined;

    switch (field.kind) {
        case 'text':
        case 'url':
            return (
                <Field label={label} hint={hint} error={error}>
                    <Input
                        type={field.kind === 'url' ? 'url' : 'text'}
                        value={text(value)}
                        onChange={(event) => onChange(event.target.value)}
                        placeholder={field.kind === 'url' ? 'https://' : undefined}
                    />
                </Field>
            );
        case 'textarea':
            return (
                <Field label={label} hint={hint} error={error}>
                    <Textarea value={text(value)} onChange={(event) => onChange(event.target.value)} rows={4} />
                </Field>
            );
        case 'rich_text':
            return (
                <div className="flex flex-col gap-1.5">
                    <span className="text-sm font-medium text-slate-700">{label}</span>
                    <div className="rounded-md border border-slate-300 bg-white px-3 py-2 text-sm">
                        <RichText html={text(value)} onChange={onChange} placeholder={label} showToolbar />
                    </div>
                    {hint && <span className="text-xs text-slate-500">{hint}</span>}
                </div>
            );
        case 'number':
            return (
                <Field label={label} hint={hint} error={error}>
                    <Input
                        type="number"
                        value={typeof value === 'number' ? value : 0}
                        onChange={(event) => onChange(Number(event.target.value) || 0)}
                    />
                </Field>
            );
        case 'color':
            return (
                <Field label={label} hint={hint} error={error}>
                    <div className="flex items-center gap-2">
                        <input
                            type="color"
                            value={text(value) || '#000000'}
                            onChange={(event) => onChange(event.target.value)}
                            className="h-9 w-12 rounded border border-slate-300"
                            aria-label={label}
                        />
                        <Input value={text(value)} onChange={(event) => onChange(event.target.value)} />
                    </div>
                </Field>
            );
        case 'select':
            return (
                <Field label={label} hint={hint} error={error}>
                    <Select value={text(value)} onChange={(event) => onChange(event.target.value)}>
                        {field.options.map((option) => (
                            <option key={option} value={option}>
                                {option}
                            </option>
                        ))}
                    </Select>
                </Field>
            );
        case 'reference':
            return (
                <Field label={label} hint={hint} error={error}>
                    <Select
                        value={typeof value === 'number' ? String(value) : ''}
                        onChange={(event) => onChange(event.target.value ? Number(event.target.value) : null)}
                    >
                        <option value="">{t('editor.plugin.choose_reference')}</option>
                        {(field.choices ?? []).map((choice) => (
                            <option key={choice.value} value={choice.value}>
                                {choice.label}
                            </option>
                        ))}
                    </Select>
                </Field>
            );
        case 'toggle':
            return (
                <Checkbox
                    label={label}
                    description={hint}
                    checked={value === true}
                    onChange={(event) => onChange(event.target.checked)}
                />
            );
        case 'image': {
            const image: PluginImage =
                value && typeof value === 'object' && !Array.isArray(value)
                    ? value
                    : { media_id: null, url: '', alt: '' };

            return (
                <div className="flex flex-col gap-1.5">
                    <span className="text-sm font-medium text-slate-700">{label}</span>
                    {image.url && <img src={image.url} alt={image.alt} className="max-h-32 rounded border" />}
                    <div className="flex gap-2">
                        <Button variant="secondary" className="px-2 py-1 text-xs" onClick={() => setPicking(true)}>
                            {t('editor.plugin.choose_image')}
                        </Button>
                        {image.url && (
                            <Button
                                variant="ghost"
                                className="px-2 py-1 text-xs"
                                onClick={() => onChange({ media_id: null, url: '', alt: '' })}
                            >
                                {t('editor.plugin.remove_image')}
                            </Button>
                        )}
                    </div>
                    {hint && <span className="text-xs text-slate-500">{hint}</span>}
                    {picking && (
                        <MediaPicker
                            kind="image"
                            onPick={(media) => {
                                onChange({ media_id: media.id, url: mediaUrl(media), alt: media.alt ?? '' });
                                setPicking(false);
                            }}
                            onClose={() => setPicking(false)}
                        />
                    )}
                </div>
            );
        }
        case 'list': {
            const items: PluginItem[] = Array.isArray(value) ? value : [];
            const blank: PluginItem = Object.fromEntries(
                field.fields.map((inner) => [inner.name, inner.kind === 'toggle' ? false : '']),
            );

            return (
                <div className="flex flex-col gap-2">
                    <span className="text-sm font-medium text-slate-700">{label}</span>
                    {items.map((item, index) => (
                        <fieldset key={index} className="rounded-md border border-slate-200 p-3">
                            <legend className="flex items-center gap-2 px-1 text-xs font-medium text-slate-500">
                                {t('editor.plugin.item', { number: index + 1 })}
                                <button
                                    type="button"
                                    className="text-red-600 hover:underline"
                                    onClick={() => onChange(items.filter((_, i) => i !== index))}
                                >
                                    {t('editor.plugin.remove_item')}
                                </button>
                            </legend>
                            <PluginFields
                                fields={field.fields}
                                values={item}
                                onChange={(next) =>
                                    onChange(items.map((current, i) => (i === index ? (next as PluginItem) : current)))
                                }
                            />
                        </fieldset>
                    ))}
                    <Button
                        variant="secondary"
                        className="self-start px-2 py-1 text-xs"
                        onClick={() => onChange([...items, blank])}
                    >
                        + {t('editor.plugin.add_item')}
                    </Button>
                    {hint && <span className="text-xs text-slate-500">{hint}</span>}
                </div>
            );
        }
    }
}
