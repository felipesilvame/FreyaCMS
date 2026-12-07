import { type ReactNode, useEffect, useRef, useState } from 'react';
import { MediaPicker } from '@/components/MediaLibrary';
import { Button, Field, Input, Select, Textarea, inputClass } from '@/components/ui';
import { useI18n } from '@/i18n';
import type { MessageKey } from '@/i18n';
import { cn, mediaUrl, newId } from '@/lib/utils';
import type { Block, BlockType, ButtonAlign, ButtonVariant, Media } from '@/types';

const blockTypes: BlockType[] = [
    'paragraph',
    'heading',
    'image',
    'list',
    'quote',
    'code',
    'embed',
    'button',
    'html',
    'separator',
];

export function blankBlock(type: BlockType, buttonText: string): Block {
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
            return { type, id };
    }
}

const blockFormats = ['p', 'h2', 'h3', 'h4'];

// execCommand('fontSize') only knows the seven legacy HTML sizes.
const fontSizes: { value: string; label: MessageKey }[] = [
    { value: '2', label: 'editor.sizes.small' },
    { value: '3', label: 'editor.sizes.normal' },
    { value: '4', label: 'editor.sizes.large' },
    { value: '5', label: 'editor.sizes.x_large' },
    { value: '6', label: 'editor.sizes.xx_large' },
];

type Formats = {
    bold: boolean;
    italic: boolean;
    underline: boolean;
    strikeThrough: boolean;
    insertUnorderedList: boolean;
    insertOrderedList: boolean;
    block: string;
    fontSize: string;
};

const noFormats: Formats = {
    bold: false,
    italic: false,
    underline: false,
    strikeThrough: false,
    insertUnorderedList: false,
    insertOrderedList: false,
    block: 'p',
    fontSize: '3',
};

function readFormats(): Formats {
    return {
        bold: document.queryCommandState('bold'),
        italic: document.queryCommandState('italic'),
        underline: document.queryCommandState('underline'),
        strikeThrough: document.queryCommandState('strikeThrough'),
        insertUnorderedList: document.queryCommandState('insertUnorderedList'),
        insertOrderedList: document.queryCommandState('insertOrderedList'),
        block: String(document.queryCommandValue('formatBlock') || 'p').toLowerCase(),
        fontSize: String(document.queryCommandValue('fontSize') || '3'),
    };
}

function ToolButton({
    label,
    active = false,
    onClick,
    className,
    children,
}: {
    label: string;
    active?: boolean;
    onClick: () => void;
    className?: string;
    children: ReactNode;
}) {
    return (
        <button
            type="button"
            title={label}
            aria-label={label}
            aria-pressed={active}
            // Keep focus (and the selection) in the editable area.
            onMouseDown={(e) => e.preventDefault()}
            onClick={onClick}
            className={cn(
                'min-w-7 rounded border px-2 py-0.5',
                active ? 'border-slate-900 bg-slate-900 text-white' : 'border-slate-200 hover:bg-slate-100',
                className,
            )}
        >
            {children}
        </button>
    );
}

const toolbarSelect = 'rounded border border-slate-200 bg-white px-1 py-0.5 text-xs hover:bg-slate-50';

function ToolbarDivider() {
    return <span aria-hidden className="mx-0.5 w-px self-stretch bg-slate-200" />;
}

/**
 * A contentEditable field for rich text. It is uncontrolled on purpose: pushing React state back into the element
 * on every keystroke would reset the caret. Selects and the color picker take focus away, so the last selection
 * inside the field is remembered and restored before each command runs.
 */
function RichText({
    html,
    onChange,
    placeholder,
    className,
}: {
    html: string;
    onChange: (html: string) => void;
    placeholder?: string;
    className?: string;
}) {
    const { t } = useI18n();
    const ref = useRef<HTMLDivElement>(null);
    const selection = useRef<Range | null>(null);
    const [formats, setFormats] = useState<Formats>(noFormats);
    const [color, setColor] = useState('#dc2626');

    useEffect(() => {
        if (ref.current && ref.current.innerHTML !== html) {
            ref.current.innerHTML = html;
        }
    }, [html]);

    useEffect(() => {
        const remember = () => {
            const current = document.getSelection();
            if (!ref.current || !current || current.rangeCount === 0) return;

            const range = current.getRangeAt(0);
            if (!ref.current.contains(range.commonAncestorContainer)) return;

            selection.current = range.cloneRange();
            setFormats(readFormats());
        };

        document.addEventListener('selectionchange', remember);
        return () => document.removeEventListener('selectionchange', remember);
    }, []);

    const exec = (command: string, value?: string, { css = false } = {}) => {
        const element = ref.current;
        if (!element) return;

        element.focus();
        const current = document.getSelection();
        if (selection.current && current) {
            current.removeAllRanges();
            current.addRange(selection.current);
        }

        // Colors and sizes become <span style> instead of legacy <font> tags; everything else stays semantic.
        document.execCommand('styleWithCSS', false, String(css));
        document.execCommand(command, false, value);
        if (css) document.execCommand('styleWithCSS', false, 'false');

        onChange(element.innerHTML);
        setFormats(readFormats());
    };

    const link = () => {
        const url = window.prompt(t('editor.link_prompt'));
        if (url) exec('createLink', url);
    };

    const isQuote = formats.block === 'blockquote';

    const formatLabel = (format: string) =>
        format === 'p' ? t('editor.blocks.paragraph.label') : t('editor.heading_level', { level: format.slice(1) });

    return (
        <div>
            <div
                className="mb-1 flex flex-wrap items-center gap-1 text-xs"
                role="toolbar"
                aria-label={t('editor.formatting')}
            >
                <select
                    aria-label={t('editor.text_style')}
                    className={toolbarSelect}
                    value={blockFormats.includes(formats.block) ? formats.block : 'p'}
                    onChange={(e) => exec('formatBlock', e.target.value)}
                >
                    {blockFormats.map((format) => (
                        <option key={format} value={format}>
                            {formatLabel(format)}
                        </option>
                    ))}
                </select>
                <select
                    aria-label={t('editor.font_size')}
                    className={toolbarSelect}
                    value={fontSizes.some((s) => s.value === formats.fontSize) ? formats.fontSize : '3'}
                    onChange={(e) => exec('fontSize', e.target.value, { css: true })}
                >
                    {fontSizes.map((size) => (
                        <option key={size.value} value={size.value}>
                            {t(size.label)}
                        </option>
                    ))}
                </select>

                <ToolbarDivider />

                <ToolButton
                    label={t('editor.bold')}
                    active={formats.bold}
                    onClick={() => exec('bold')}
                    className="font-bold"
                >
                    B
                </ToolButton>
                <ToolButton
                    label={t('editor.italic')}
                    active={formats.italic}
                    onClick={() => exec('italic')}
                    className="italic"
                >
                    I
                </ToolButton>
                <ToolButton
                    label={t('editor.underline')}
                    active={formats.underline}
                    onClick={() => exec('underline')}
                    className="underline"
                >
                    U
                </ToolButton>
                <ToolButton
                    label={t('editor.strikethrough')}
                    active={formats.strikeThrough}
                    onClick={() => exec('strikeThrough')}
                    className="line-through"
                >
                    S
                </ToolButton>
                <span className="flex items-center gap-0.5">
                    <ToolButton label={t('editor.apply_color')} onClick={() => exec('foreColor', color, { css: true })}>
                        <span className="border-b-[3px] px-0.5 font-semibold" style={{ borderColor: color }}>
                            A
                        </span>
                    </ToolButton>
                    <input
                        type="color"
                        aria-label={t('editor.pick_color')}
                        value={color}
                        onChange={(e) => {
                            setColor(e.target.value);
                            exec('foreColor', e.target.value, { css: true });
                        }}
                        className="h-6 w-6 cursor-pointer rounded border border-slate-200 bg-white p-0.5"
                    />
                </span>

                <ToolbarDivider />

                <ToolButton
                    label={t('editor.bulleted_list')}
                    active={formats.insertUnorderedList}
                    onClick={() => exec('insertUnorderedList')}
                >
                    • {t('editor.list_mark')}
                </ToolButton>
                <ToolButton
                    label={t('editor.numbered_list')}
                    active={formats.insertOrderedList}
                    onClick={() => exec('insertOrderedList')}
                >
                    1. {t('editor.list_mark')}
                </ToolButton>
                <ToolButton
                    label={t('editor.blocks.quote.label')}
                    active={isQuote}
                    onClick={() => exec('formatBlock', isQuote ? 'p' : 'blockquote')}
                >
                    “ {t('editor.blocks.quote.label')}
                </ToolButton>

                <ToolbarDivider />

                <ToolButton label={t('editor.link')} onClick={link}>
                    {t('editor.link')}
                </ToolButton>
                <ToolButton label={t('editor.unlink')} onClick={() => exec('unlink')}>
                    {t('editor.unlink')}
                </ToolButton>
                <ToolButton label={t('editor.clear_formatting')} onClick={() => exec('removeFormat')}>
                    {t('editor.clear')}
                </ToolButton>
            </div>
            <div
                ref={ref}
                contentEditable
                suppressContentEditableWarning
                role="textbox"
                aria-multiline="true"
                data-placeholder={placeholder}
                // Enter starts a new <p> rather than the browser's default <div>, which the server would strip.
                onFocus={() => document.execCommand('defaultParagraphSeparator', false, 'p')}
                onInput={(event) => onChange(event.currentTarget.innerHTML)}
                onBlur={(event) => onChange(event.currentTarget.innerHTML)}
                className={cn(inputClass, 'rich-input min-h-20 whitespace-pre-wrap', className)}
            />
        </div>
    );
}

function BlockFields({
    block,
    onChange,
    onPickImage,
}: {
    block: Block;
    onChange: (block: Block) => void;
    onPickImage: () => void;
}) {
    const { t } = useI18n();

    switch (block.type) {
        case 'paragraph':
            return (
                <RichText
                    html={block.html}
                    onChange={(html) => onChange({ ...block, html })}
                    placeholder={t('editor.start_writing')}
                />
            );
        case 'heading':
            return (
                <div className="flex gap-2">
                    <Select
                        value={block.level}
                        onChange={(e) => onChange({ ...block, level: Number(e.target.value) })}
                        className="w-24"
                    >
                        <option value={2}>H2</option>
                        <option value={3}>H3</option>
                        <option value={4}>H4</option>
                    </Select>
                    <Input
                        value={block.text}
                        onChange={(e) => onChange({ ...block, text: e.target.value })}
                        placeholder={t('editor.heading_placeholder')}
                        className="text-lg font-semibold"
                    />
                </div>
            );
        case 'image':
            return (
                <div className="flex flex-col gap-3 sm:flex-row">
                    <div className="flex w-full flex-col items-center justify-center gap-2 rounded-md border border-dashed border-slate-300 bg-slate-50 p-3 sm:w-56">
                        {block.url ? (
                            <img src={block.url} alt={block.alt} className="max-h-40 rounded object-contain" />
                        ) : (
                            <p className="text-xs text-slate-500">{t('editor.no_image')}</p>
                        )}
                        <Button variant="secondary" onClick={onPickImage}>
                            {block.url ? t('common.replace') : t('common.choose_image')}
                        </Button>
                    </div>
                    <div className="flex flex-1 flex-col gap-2">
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
                </div>
            );
        case 'quote':
            return (
                <div className="flex flex-col gap-2">
                    <Textarea
                        value={block.text}
                        onChange={(e) => onChange({ ...block, text: e.target.value })}
                        placeholder={t('editor.blocks.quote.label')}
                        className="italic"
                    />
                    <Input
                        value={block.cite}
                        onChange={(e) => onChange({ ...block, cite: e.target.value })}
                        placeholder={t('editor.citation_placeholder')}
                    />
                </div>
            );
        case 'list':
            return (
                <div className="flex flex-col gap-2">
                    <label className="flex items-center gap-2 text-sm">
                        <input
                            type="checkbox"
                            checked={block.ordered}
                            onChange={(e) => onChange({ ...block, ordered: e.target.checked })}
                        />{' '}
                        {t('editor.numbered_list')}
                    </label>
                    {block.items.map((item, index) => (
                        <div key={index} className="flex items-center gap-2">
                            <span className="w-5 text-right text-xs text-slate-400">
                                {block.ordered ? `${index + 1}.` : '•'}
                            </span>
                            <Input
                                value={item}
                                onChange={(e) =>
                                    onChange({
                                        ...block,
                                        items: block.items.map((value, i) => (i === index ? e.target.value : value)),
                                    })
                                }
                                onKeyDown={(e) => {
                                    if (e.key === 'Enter') {
                                        e.preventDefault();
                                        const items = [...block.items];
                                        items.splice(index + 1, 0, '');
                                        onChange({ ...block, items });
                                    }
                                }}
                            />
                            <Button
                                variant="ghost"
                                aria-label={t('editor.remove_item')}
                                disabled={block.items.length === 1}
                                onClick={() => onChange({ ...block, items: block.items.filter((_, i) => i !== index) })}
                            >
                                ✕
                            </Button>
                        </div>
                    ))}
                    <Button
                        variant="ghost"
                        className="self-start"
                        onClick={() => onChange({ ...block, items: [...block.items, ''] })}
                    >
                        + {t('editor.add_item')}
                    </Button>
                </div>
            );
        case 'code':
            return (
                <div className="flex flex-col gap-2">
                    <Input
                        value={block.language}
                        onChange={(e) => onChange({ ...block, language: e.target.value })}
                        placeholder={t('editor.language_placeholder')}
                        className="w-48"
                    />
                    <Textarea
                        value={block.code}
                        onChange={(e) => onChange({ ...block, code: e.target.value })}
                        className="font-mono text-xs"
                        rows={8}
                        spellCheck={false}
                    />
                </div>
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
            return (
                <Field label={t('editor.blocks.html.label')} hint={t('editor.html_hint')}>
                    <Textarea
                        value={block.html}
                        onChange={(e) => onChange({ ...block, html: e.target.value })}
                        className="font-mono text-xs"
                        rows={6}
                        spellCheck={false}
                    />
                </Field>
            );
        case 'button':
            return (
                <div className="flex flex-col gap-3">
                    <div className="grid gap-2 sm:grid-cols-2">
                        <Input
                            value={block.text}
                            onChange={(e) => onChange({ ...block, text: e.target.value })}
                            placeholder={t('editor.button_label')}
                        />
                        <Input
                            value={block.url}
                            onChange={(e) => onChange({ ...block, url: e.target.value })}
                            placeholder={t('editor.button_url_placeholder')}
                        />
                    </div>
                    <div className="grid gap-2 sm:grid-cols-3 sm:items-end">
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
                        <label className="flex items-center gap-2 pb-2 text-sm">
                            <input
                                type="checkbox"
                                checked={block.full_width ?? false}
                                onChange={(e) => onChange({ ...block, full_width: e.target.checked })}
                            />
                            {t('editor.full_width')}
                        </label>
                    </div>
                </div>
            );
        case 'separator':
            return <hr className="border-slate-300" />;
    }
}

function AddBlockMenu({ onAdd }: { onAdd: (type: BlockType) => void }) {
    const { t } = useI18n();
    const [open, setOpen] = useState(false);

    return (
        <div className="relative flex justify-center">
            <button
                type="button"
                onClick={() => setOpen((value) => !value)}
                className="rounded-full border border-slate-300 bg-white px-3 py-1 text-xs font-medium text-slate-600 shadow-sm hover:border-slate-900 hover:text-slate-900"
                aria-expanded={open}
            >
                + {t('editor.add_block')}
            </button>
            {open && (
                <div className="absolute top-full z-20 mt-2 grid w-80 grid-cols-2 gap-1 rounded-lg border border-slate-200 bg-white p-2 shadow-xl">
                    {blockTypes.map((type) => (
                        <button
                            key={type}
                            type="button"
                            onClick={() => {
                                onAdd(type);
                                setOpen(false);
                            }}
                            className="rounded-md px-3 py-2 text-left hover:bg-slate-100"
                        >
                            <span className="block text-sm font-medium text-slate-800">
                                {t(`editor.blocks.${type}.label`)}
                            </span>
                            <span className="block text-xs text-slate-500">{t(`editor.blocks.${type}.hint`)}</span>
                        </button>
                    ))}
                </div>
            )}
        </div>
    );
}

export default function BlockEditor({ blocks, onChange }: { blocks: Block[]; onChange: (blocks: Block[]) => void }) {
    const { t } = useI18n();
    const [picking, setPicking] = useState<string | null>(null);

    const update = (index: number, block: Block) => onChange(blocks.map((item, i) => (i === index ? block : item)));
    const remove = (index: number) => onChange(blocks.filter((_, i) => i !== index));
    const insert = (index: number, type: BlockType) => {
        const next = [...blocks];
        next.splice(index, 0, blankBlock(type, t('editor.button_default')));
        onChange(next);
    };
    const move = (index: number, direction: -1 | 1) => {
        const target = index + direction;
        if (target < 0 || target >= blocks.length) return;
        const next = [...blocks];
        [next[index], next[target]] = [next[target], next[index]];
        onChange(next);
    };

    const picked = (media: Media) => {
        onChange(
            blocks.map((block) =>
                block.id === picking && block.type === 'image'
                    ? {
                          ...block,
                          media_id: media.id,
                          url: mediaUrl(media),
                          alt: block.alt || (media.alt ?? ''),
                          caption: block.caption || (media.caption ?? ''),
                      }
                    : block,
            ),
        );
        setPicking(null);
    };

    return (
        <div className="flex flex-col gap-3">
            {blocks.length === 0 && (
                <p className="rounded-md border border-dashed border-slate-300 p-6 text-center text-sm text-slate-500">
                    {t('editor.empty')}
                </p>
            )}

            {blocks.map((block, index) => (
                <div key={block.id} className="group rounded-lg border border-slate-200 bg-white shadow-sm">
                    <div className="flex items-center justify-between gap-2 border-b border-slate-100 px-3 py-1.5">
                        <span className="text-xs font-semibold tracking-wide text-slate-500 uppercase">
                            {t(`editor.blocks.${block.type}.label`)}
                        </span>
                        <div className="flex items-center gap-1 text-xs">
                            <Button
                                variant="ghost"
                                className="px-2 py-1"
                                aria-label={t('common.move_up')}
                                disabled={index === 0}
                                onClick={() => move(index, -1)}
                            >
                                ↑
                            </Button>
                            <Button
                                variant="ghost"
                                className="px-2 py-1"
                                aria-label={t('common.move_down')}
                                disabled={index === blocks.length - 1}
                                onClick={() => move(index, 1)}
                            >
                                ↓
                            </Button>
                            <Button
                                variant="ghost"
                                className="px-2 py-1 text-red-600"
                                aria-label={t('editor.delete_block')}
                                onClick={() => remove(index)}
                            >
                                ✕
                            </Button>
                        </div>
                    </div>
                    <div className="p-3">
                        <BlockFields
                            block={block}
                            onChange={(next) => update(index, next)}
                            onPickImage={() => setPicking(block.id)}
                        />
                    </div>
                </div>
            ))}

            <AddBlockMenu onAdd={(type) => insert(blocks.length, type)} />

            {picking && <MediaPicker kind="image" onPick={picked} onClose={() => setPicking(null)} />}
        </div>
    );
}
