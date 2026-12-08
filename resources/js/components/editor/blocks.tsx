import { useEffect, useRef, useState } from 'react';
import { RenderedBlock } from '@/components/BlockRenderer';
import PluginFields from '@/components/PluginFields';
import { Button, Checkbox, Field, Input, Select, Textarea } from '@/components/ui';
import { useI18n } from '@/i18n';
import { postJson } from '@/lib/http';
import { cn, newId } from '@/lib/utils';
import type {
    Block,
    BlockType,
    ButtonAlign,
    ButtonVariant,
    ContentBlock,
    PluginBlock,
    PluginBlockType,
    PluginValues,
} from '@/types';
import InlineText from './InlineText';
import RichText from './RichText';
import { MAX_COLUMNS, withColumnCount } from './tree';

/** The block types FreyaCMS ships with. Plugins add theirs through `PluginBlockType`. */
export type BuiltinBlockType = Exclude<BlockType, 'plugin'>;

export const blockTypes: BuiltinBlockType[] = [
    'paragraph',
    'heading',
    'image',
    'list',
    'quote',
    'columns',
    'button',
    'code',
    'embed',
    'html',
    'separator',
];

/** Templates also get the slot their inheriting posts and pages are placed in. */
export const templateBlockTypes: BuiltinBlockType[] = [...blockTypes, 'content'];

export const blockIcons: Record<BlockType, string> = {
    paragraph: '¶',
    heading: 'H',
    image: '▣',
    list: '☰',
    quote: '❝',
    columns: '▥',
    button: '⬭',
    code: '</>',
    embed: '▶',
    html: '#',
    separator: '—',
    content: '⧈',
    plugin: '⧉',
};

/** The plugin block type a block belongs to, when its plugin is installed and turned on. */
export function pluginTypeOf(block: PluginBlock, plugins: PluginBlockType[]): PluginBlockType | undefined {
    return plugins.find((type) => type.plugin === block.plugin && type.type === block.block);
}

export function blankPluginBlock(type: PluginBlockType): PluginBlock {
    return {
        type: 'plugin',
        id: newId(),
        plugin: type.plugin,
        block: type.type,
        version: type.version,
        data: structuredClone(type.defaults),
        html: '',
    };
}

export function blankBlock(type: BuiltinBlockType, buttonText: string): Block {
    const id = newId();

    switch (type) {
        case 'paragraph':
            return { type, id, html: '' };
        case 'heading':
            return { type, id, level: 2, text: '' };
        case 'image':
            return { type, id, media_id: null, url: '', alt: '', caption: '' };
        case 'quote':
            return { type, id, text: '', cite: '' };
        case 'list':
            return { type, id, ordered: false, items: [''] };
        case 'code':
            return { type, id, language: '', code: '' };
        case 'embed':
            return { type, id, url: '' };
        case 'html':
            return { type, id, html: '' };
        case 'button':
            return { type, id, text: buttonText, url: '', align: 'left', variant: 'primary', full_width: false };
        case 'separator':
        case 'content':
            return { type, id };
        case 'columns':
            return {
                type,
                id,
                columns: [0, 1].map(() => ({ id: newId(), blocks: [{ type: 'paragraph', id: newId(), html: '' }] })),
            };
    }
}

/** A player URL for previewing an embed before the server normalizes it on save. */
export function embedPreview(url: string): string | null {
    const youtube = url.match(/(?:youtube(?:-nocookie)?\.com\/(?:watch\?(?:.*&)?v=|embed\/)|youtu\.be\/)([\w-]+)/i);
    if (youtube) return `https://www.youtube-nocookie.com/embed/${youtube[1]}`;

    const vimeo = url.match(/vimeo\.com\/(?:video\/)?(\d+)/i);
    if (vimeo) return `https://player.vimeo.com/video/${vimeo[1]}`;

    return null;
}

const buttonVariants: Record<ButtonVariant, string> = {
    primary: 'border-transparent bg-accent text-white',
    secondary: 'border-transparent bg-slate-800 text-white',
    outline: 'border-accent bg-transparent text-accent',
    ghost: 'border-transparent bg-transparent text-accent',
};

function Placeholder({ label, children }: { label: string; children?: React.ReactNode }) {
    return (
        <div className="editor-chrome flex flex-col items-center justify-center gap-2 rounded-md border border-dashed border-slate-300 bg-slate-50/80 p-6 text-center text-sm text-slate-500">
            <span>{label}</span>
            {children}
        </div>
    );
}

/** A content block drawn as it will look on the site, with its text editable in place. */
export function BlockContent({
    block,
    selected,
    onChange,
    onPickImage,
    plugins,
}: {
    block: ContentBlock;
    selected: boolean;
    onChange: (block: ContentBlock) => void;
    onPickImage: () => void;
    plugins: PluginBlockType[];
}) {
    const { t } = useI18n();

    switch (block.type) {
        case 'paragraph':
            return (
                <RichText
                    html={block.html}
                    onChange={(html) => onChange({ ...block, html })}
                    placeholder={t('editor.start_writing')}
                    showToolbar={selected}
                />
            );
        case 'heading': {
            const Tag = `h${Math.min(Math.max(block.level, 2), 4)}` as 'h2' | 'h3' | 'h4';
            return (
                <Tag className="mt-0!">
                    <InlineText
                        value={block.text}
                        onChange={(text) => onChange({ ...block, text })}
                        placeholder={t('editor.heading_placeholder')}
                    />
                </Tag>
            );
        }
        case 'image':
            return block.url ? (
                <figure>
                    <img src={block.url} alt={block.alt} />
                    <figcaption>
                        <InlineText
                            value={block.caption}
                            onChange={(caption) => onChange({ ...block, caption })}
                            placeholder={t('editor.caption_placeholder')}
                        />
                    </figcaption>
                </figure>
            ) : (
                <Placeholder label={t('editor.no_image')}>
                    <Button variant="secondary" onClick={onPickImage}>
                        {t('common.choose_image')}
                    </Button>
                </Placeholder>
            );
        case 'quote':
            return (
                <blockquote>
                    <InlineText
                        value={block.text}
                        onChange={(text) => onChange({ ...block, text })}
                        placeholder={t('editor.blocks.quote.label')}
                    />
                    <cite>
                        <InlineText
                            value={block.cite}
                            onChange={(cite) => onChange({ ...block, cite })}
                            placeholder={t('editor.citation_placeholder')}
                        />
                    </cite>
                </blockquote>
            );
        case 'list':
            return <ListContent block={block} onChange={onChange} />;
        case 'code':
            return (
                <pre data-language={block.language || undefined}>
                    <textarea
                        value={block.code}
                        onChange={(event) => onChange({ ...block, code: event.target.value })}
                        rows={Math.max(3, block.code.split('\n').length)}
                        spellCheck={false}
                        placeholder={t('editor.code_placeholder')}
                        className="block w-full resize-none bg-transparent font-mono outline-none placeholder:text-slate-500"
                    />
                </pre>
            );
        case 'embed': {
            const preview = embedPreview(block.url);
            return preview ? (
                <div className="embed">
                    <iframe src={preview} title={t('site.embedded_video')} className="pointer-events-none" />
                </div>
            ) : (
                <Placeholder label={t('editor.video_url_hint')}>
                    <Input
                        type="url"
                        value={block.url}
                        onChange={(event) => onChange({ ...block, url: event.target.value })}
                        placeholder="https://www.youtube.com/watch?v=…"
                        className="max-w-md"
                    />
                </Placeholder>
            );
        }
        case 'html':
            return selected ? (
                <Textarea
                    value={block.html}
                    onChange={(event) => onChange({ ...block, html: event.target.value })}
                    className="editor-chrome font-mono text-xs"
                    rows={6}
                    spellCheck={false}
                    placeholder="<div>…</div>"
                />
            ) : block.html.trim() ? (
                <RenderedBlock block={block} />
            ) : (
                <Placeholder label={t('editor.blocks.html.hint')} />
            );
        case 'button':
            return (
                <div
                    className={cn(
                        'my-4 flex',
                        block.align === 'center' && 'justify-center',
                        block.align === 'right' && 'justify-end',
                    )}
                >
                    <span
                        className={cn(
                            'inline-flex items-center justify-center rounded-md border px-5 py-2.5 font-medium',
                            buttonVariants[block.variant ?? 'primary'],
                            block.full_width && 'w-full',
                        )}
                    >
                        <InlineText
                            value={block.text}
                            onChange={(text) => onChange({ ...block, text })}
                            placeholder={t('editor.button_label')}
                            className="text-center"
                        />
                    </span>
                </div>
            );
        case 'separator':
        case 'content':
            return <RenderedBlock block={block} />;
        case 'plugin':
            return <PluginContent block={block} type={pluginTypeOf(block, plugins)} onChange={onChange} />;
    }
}

interface Preview {
    html: string | null;
    data: PluginValues | null;
    error: string | null;
}

/**
 * A plugin block as the plugin renders it. Its fields are edited in the sidebar, and each change asks the
 * server to run the plugin again, so the canvas always shows sanitized HTML and never runs plugin code.
 */
function PluginContent({
    block,
    type,
    onChange,
}: {
    block: PluginBlock;
    type: PluginBlockType | undefined;
    onChange: (block: ContentBlock) => void;
}) {
    const { t } = useI18n();
    const [error, setError] = useState<string | null>(null);
    const latest = useRef(block);
    latest.current = block;
    const data = JSON.stringify(block.data);

    useEffect(() => {
        if (!type) return;

        let cancelled = false;
        const timer = window.setTimeout(() => {
            postJson<Preview>(`/admin/plugins/${block.plugin}/preview`, { block: block.block, data: JSON.parse(data) })
                .then((preview) => {
                    if (cancelled) return;
                    setError(preview.error);

                    if (preview.html !== null && preview.html !== latest.current.html) {
                        onChange({ ...latest.current, html: preview.html, version: type.version });
                    }
                })
                .catch((reason: unknown) => {
                    if (!cancelled) setError(reason instanceof Error ? reason.message : String(reason));
                });
        }, 350);

        return () => {
            cancelled = true;
            window.clearTimeout(timer);
        };
        // Only the block's data decides when to render again; `onChange` changes identity on every edit.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [data, block.plugin, block.block, type?.version]);

    return (
        <div className={cn(!type && 'opacity-60')}>
            {block.html.trim() ? (
                <div className="pointer-events-none">
                    <RenderedBlock block={block} />
                </div>
            ) : (
                <Placeholder label={type ? `${type.label}: ${t('editor.plugin.empty')}` : block.block} />
            )}
            {!type && <p className="editor-chrome mt-1 text-xs text-amber-700">{t('editor.plugin.unavailable')}</p>}
            {error && <p className="editor-chrome mt-1 text-xs text-red-600">{t('editor.plugin.failed', { error })}</p>}
        </div>
    );
}

function ListContent({
    block,
    onChange,
}: {
    block: Extract<ContentBlock, { type: 'list' }>;
    onChange: (block: ContentBlock) => void;
}) {
    const { t } = useI18n();
    const Tag = block.ordered ? 'ol' : 'ul';

    const setItem = (index: number, value: string) =>
        onChange({ ...block, items: block.items.map((item, i) => (i === index ? value : item)) });

    const addAfter = (index: number) => {
        const items = [...block.items];
        items.splice(index + 1, 0, '');
        onChange({ ...block, items });
    };

    const removeItem = (index: number) => {
        if (block.items.length === 1) return;
        onChange({ ...block, items: block.items.filter((_, i) => i !== index) });
    };

    return (
        <Tag>
            {block.items.map((item, index) => (
                <li key={`${block.id}-${index}-${block.items.length}`}>
                    <InlineText
                        rich
                        value={item}
                        onChange={(value) => setItem(index, value)}
                        onEnter={() => addAfter(index)}
                        onBackspaceEmpty={() => removeItem(index)}
                        placeholder={t('editor.list_item_placeholder')}
                        focusOnMount={index > 0 && item === ''}
                    />
                </li>
            ))}
        </Tag>
    );
}

/** The selected block's options, shown in the editor's sidebar like Gutenberg's block inspector. */
export function BlockSettings({
    block,
    onChange,
    onPickImage,
    plugins,
}: {
    block: Block;
    onChange: (block: Block) => void;
    onPickImage: () => void;
    plugins: PluginBlockType[];
}) {
    const { t } = useI18n();

    switch (block.type) {
        case 'paragraph':
            return <p className="text-xs text-slate-500">{t('editor.paragraph_settings_hint')}</p>;
        case 'heading':
            return (
                <Field label={t('editor.level')}>
                    <div className="flex gap-1">
                        {[2, 3, 4].map((level) => (
                            <Button
                                key={level}
                                variant={block.level === level ? 'primary' : 'secondary'}
                                className="flex-1 px-2 py-1"
                                onClick={() => onChange({ ...block, level })}
                            >
                                H{level}
                            </Button>
                        ))}
                    </div>
                </Field>
            );
        case 'image':
            return (
                <div className="flex flex-col gap-3">
                    <Button variant="secondary" onClick={onPickImage}>
                        {block.url ? t('common.replace') : t('common.choose_image')}
                    </Button>
                    <Field label={t('common.alt_text')} hint={t('editor.image_alt_hint')}>
                        <Input value={block.alt} onChange={(e) => onChange({ ...block, alt: e.target.value })} />
                    </Field>
                    <Field label={t('common.caption')}>
                        <Input
                            value={block.caption}
                            onChange={(e) => onChange({ ...block, caption: e.target.value })}
                        />
                    </Field>
                </div>
            );
        case 'quote':
            return (
                <Field label={t('editor.citation_placeholder')}>
                    <Input value={block.cite} onChange={(e) => onChange({ ...block, cite: e.target.value })} />
                </Field>
            );
        case 'list':
            return (
                <Checkbox
                    label={t('editor.numbered_list')}
                    checked={block.ordered}
                    onChange={(e) => onChange({ ...block, ordered: e.target.checked })}
                />
            );
        case 'code':
            return (
                <Field label={t('editor.language')}>
                    <Input
                        value={block.language}
                        onChange={(e) => onChange({ ...block, language: e.target.value })}
                        placeholder={t('editor.language_placeholder')}
                    />
                </Field>
            );
        case 'embed':
            return (
                <Field label={t('editor.video_url')} hint={t('editor.video_url_hint')}>
                    <Input
                        type="url"
                        value={block.url}
                        onChange={(e) => onChange({ ...block, url: e.target.value })}
                        placeholder="https://www.youtube.com/watch?v=…"
                    />
                </Field>
            );
        case 'html':
            return <p className="text-xs text-slate-500">{t('editor.html_hint')}</p>;
        case 'button':
            return (
                <div className="flex flex-col gap-3">
                    <Field label={t('editor.link')}>
                        <Input
                            value={block.url}
                            onChange={(e) => onChange({ ...block, url: e.target.value })}
                            placeholder={t('editor.button_url_placeholder')}
                        />
                    </Field>
                    <Field label={t('editor.position')}>
                        <Select
                            value={block.align ?? 'left'}
                            onChange={(e) => onChange({ ...block, align: e.target.value as ButtonAlign })}
                        >
                            <option value="left">{t('editor.align.left')}</option>
                            <option value="center">{t('editor.align.center')}</option>
                            <option value="right">{t('editor.align.right')}</option>
                        </Select>
                    </Field>
                    <Field label={t('editor.variant')}>
                        <Select
                            value={block.variant ?? 'primary'}
                            onChange={(e) => onChange({ ...block, variant: e.target.value as ButtonVariant })}
                        >
                            <option value="primary">{t('editor.variants.primary')}</option>
                            <option value="secondary">{t('editor.variants.secondary')}</option>
                            <option value="outline">{t('editor.variants.outline')}</option>
                            <option value="ghost">{t('editor.variants.ghost')}</option>
                        </Select>
                    </Field>
                    <Checkbox
                        label={t('editor.full_width')}
                        checked={block.full_width ?? false}
                        onChange={(e) => onChange({ ...block, full_width: e.target.checked })}
                    />
                </div>
            );
        case 'separator':
            return <p className="text-xs text-slate-500">{t('editor.blocks.separator.hint')}</p>;
        case 'content':
            return <p className="text-xs text-slate-500">{t('editor.blocks.content.settings_hint')}</p>;
        case 'plugin': {
            const type = pluginTypeOf(block, plugins);

            return type ? (
                <PluginFields
                    fields={type.fields}
                    values={block.data}
                    onChange={(data) => onChange({ ...block, data })}
                />
            ) : (
                <p className="text-xs text-amber-700">{t('editor.plugin.unavailable')}</p>
            );
        }
        case 'columns':
            return (
                <Field label={t('editor.column_count')} hint={t('editor.column_count_hint')}>
                    <div className="flex gap-1">
                        {Array.from({ length: MAX_COLUMNS }, (_, i) => i + 1).map((count) => (
                            <Button
                                key={count}
                                variant={block.columns.length === count ? 'primary' : 'secondary'}
                                className="flex-1 px-2 py-1"
                                onClick={() => onChange(withColumnCount(block, count))}
                                aria-label={t('editor.columns_n', { count })}
                            >
                                <span className="flex gap-0.5" aria-hidden>
                                    {Array.from({ length: count }, (_, i) => (
                                        <span key={i} className="h-3 w-2 rounded-sm bg-current" />
                                    ))}
                                </span>
                            </Button>
                        ))}
                    </div>
                </Field>
            );
    }
}
