import { type ReactNode, useEffect, useRef, useState } from 'react';
import { MediaPicker } from '@/components/MediaLibrary';
import { Button, Field, Input, Select, Textarea, inputClass } from '@/components/ui';
import { cn, mediaUrl, newId } from '@/lib/utils';
import type { Block, BlockType, ButtonAlign, ButtonVariant, Media } from '@/types';

const blockTypes: { type: BlockType; label: string; hint: string }[] = [
    { type: 'paragraph', label: 'Paragraph', hint: 'Rich text, lists, quotes' },
    { type: 'heading', label: 'Heading', hint: 'Section title' },
    { type: 'image', label: 'Image', hint: 'From the media library' },
    { type: 'list', label: 'List', hint: 'Bulleted or numbered' },
    { type: 'quote', label: 'Quote', hint: 'Pull quote with citation' },
    { type: 'code', label: 'Code', hint: 'Preformatted snippet' },
    { type: 'embed', label: 'Embed', hint: 'YouTube or Vimeo' },
    { type: 'button', label: 'Button', hint: 'Call to action' },
    { type: 'html', label: 'HTML', hint: 'Custom markup' },
    { type: 'separator', label: 'Separator', hint: 'Horizontal rule' },
];

export function blankBlock(type: BlockType): Block {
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
            return { type, id, text: 'Learn more', url: '', align: 'left', variant: 'primary', full_width: false };
        case 'separator':
            return { type, id };
    }
}

const blockFormats = [
    { value: 'p', label: 'Paragraph' },
    { value: 'h2', label: 'Heading 2' },
    { value: 'h3', label: 'Heading 3' },
    { value: 'h4', label: 'Heading 4' },
];

// execCommand('fontSize') only knows the seven legacy HTML sizes.
const fontSizes = [
    { value: '2', label: 'Small' },
    { value: '3', label: 'Normal' },
    { value: '4', label: 'Large' },
    { value: '5', label: 'X-Large' },
    { value: '6', label: 'XX-Large' },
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
        const url = window.prompt('Link URL');
        if (url) exec('createLink', url);
    };

    const isQuote = formats.block === 'blockquote';

    return (
        <div>
            <div className="mb-1 flex flex-wrap items-center gap-1 text-xs" role="toolbar" aria-label="Formatting">
                <select
                    aria-label="Text style"
                    className={toolbarSelect}
                    value={blockFormats.some((f) => f.value === formats.block) ? formats.block : 'p'}
                    onChange={(e) => exec('formatBlock', e.target.value)}
                >
                    {blockFormats.map((format) => (
                        <option key={format.value} value={format.value}>
                            {format.label}
                        </option>
                    ))}
                </select>
                <select
                    aria-label="Font size"
                    className={toolbarSelect}
                    value={fontSizes.some((s) => s.value === formats.fontSize) ? formats.fontSize : '3'}
                    onChange={(e) => exec('fontSize', e.target.value, { css: true })}
                >
                    {fontSizes.map((size) => (
                        <option key={size.value} value={size.value}>
                            {size.label}
                        </option>
                    ))}
                </select>

                <ToolbarDivider />

                <ToolButton label="Bold" active={formats.bold} onClick={() => exec('bold')} className="font-bold">
                    B
                </ToolButton>
                <ToolButton label="Italic" active={formats.italic} onClick={() => exec('italic')} className="italic">
                    I
                </ToolButton>
                <ToolButton
                    label="Underline"
                    active={formats.underline}
                    onClick={() => exec('underline')}
                    className="underline"
                >
                    U
                </ToolButton>
                <ToolButton
                    label="Strikethrough"
                    active={formats.strikeThrough}
                    onClick={() => exec('strikeThrough')}
                    className="line-through"
                >
                    S
                </ToolButton>
                <span className="flex items-center gap-0.5">
                    <ToolButton label="Apply font color" onClick={() => exec('foreColor', color, { css: true })}>
                        <span className="border-b-[3px] px-0.5 font-semibold" style={{ borderColor: color }}>
                            A
                        </span>
                    </ToolButton>
                    <input
                        type="color"
                        aria-label="Pick font color"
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
                    label="Bulleted list"
                    active={formats.insertUnorderedList}
                    onClick={() => exec('insertUnorderedList')}
                >
                    • List
                </ToolButton>
                <ToolButton
                    label="Numbered list"
                    active={formats.insertOrderedList}
                    onClick={() => exec('insertOrderedList')}
                >
                    1. List
                </ToolButton>
                <ToolButton
                    label="Quote"
                    active={isQuote}
                    onClick={() => exec('formatBlock', isQuote ? 'p' : 'blockquote')}
                >
                    “ Quote
                </ToolButton>

                <ToolbarDivider />

                <ToolButton label="Link" onClick={link}>
                    Link
                </ToolButton>
                <ToolButton label="Unlink" onClick={() => exec('unlink')}>
                    Unlink
                </ToolButton>
                <ToolButton label="Clear formatting" onClick={() => exec('removeFormat')}>
                    Clear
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
    switch (block.type) {
        case 'paragraph':
            return (
                <RichText
                    html={block.html}
                    onChange={(html) => onChange({ ...block, html })}
                    placeholder="Start writing…"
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
                        placeholder="Heading text"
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
                            <p className="text-xs text-slate-500">No image selected</p>
                        )}
                        <Button variant="secondary" onClick={onPickImage}>
                            {block.url ? 'Replace' : 'Choose image'}
                        </Button>
                    </div>
                    <div className="flex flex-1 flex-col gap-2">
                        <Field label="Alt text" hint="Describe the image for screen readers and search engines.">
                            <Input value={block.alt} onChange={(e) => onChange({ ...block, alt: e.target.value })} />
                        </Field>
                        <Field label="Caption">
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
                        placeholder="Quote"
                        className="italic"
                    />
                    <Input
                        value={block.cite}
                        onChange={(e) => onChange({ ...block, cite: e.target.value })}
                        placeholder="Citation (optional)"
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
                        Numbered list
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
                                aria-label="Remove item"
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
                        + Add item
                    </Button>
                </div>
            );
        case 'code':
            return (
                <div className="flex flex-col gap-2">
                    <Input
                        value={block.language}
                        onChange={(e) => onChange({ ...block, language: e.target.value })}
                        placeholder="Language (e.g. rust)"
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
                <Field label="Video URL" hint="Paste a YouTube or Vimeo link. Other hosts are not embedded.">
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
                <Field label="HTML" hint="Scripts, styles and event handlers are removed when saving.">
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
                            placeholder="Button label"
                        />
                        <Input
                            value={block.url}
                            onChange={(e) => onChange({ ...block, url: e.target.value })}
                            placeholder="https://… or /page"
                        />
                    </div>
                    <div className="grid gap-2 sm:grid-cols-3 sm:items-end">
                        <Field label="Position">
                            <Select
                                value={block.align ?? 'left'}
                                onChange={(e) => onChange({ ...block, align: e.target.value as ButtonAlign })}
                            >
                                <option value="left">Left</option>
                                <option value="center">Center</option>
                                <option value="right">Right</option>
                            </Select>
                        </Field>
                        <Field label="Variant">
                            <Select
                                value={block.variant ?? 'primary'}
                                onChange={(e) => onChange({ ...block, variant: e.target.value as ButtonVariant })}
                            >
                                <option value="primary">Primary</option>
                                <option value="secondary">Secondary</option>
                                <option value="outline">Outline</option>
                                <option value="ghost">Ghost</option>
                            </Select>
                        </Field>
                        <label className="flex items-center gap-2 pb-2 text-sm">
                            <input
                                type="checkbox"
                                checked={block.full_width ?? false}
                                onChange={(e) => onChange({ ...block, full_width: e.target.checked })}
                            />
                            Full width
                        </label>
                    </div>
                </div>
            );
        case 'separator':
            return <hr className="border-slate-300" />;
    }
}

function AddBlockMenu({ onAdd }: { onAdd: (type: BlockType) => void }) {
    const [open, setOpen] = useState(false);

    return (
        <div className="relative flex justify-center">
            <button
                type="button"
                onClick={() => setOpen((value) => !value)}
                className="rounded-full border border-slate-300 bg-white px-3 py-1 text-xs font-medium text-slate-600 shadow-sm hover:border-slate-900 hover:text-slate-900"
                aria-expanded={open}
            >
                + Add block
            </button>
            {open && (
                <div className="absolute top-full z-20 mt-2 grid w-80 grid-cols-2 gap-1 rounded-lg border border-slate-200 bg-white p-2 shadow-xl">
                    {blockTypes.map((item) => (
                        <button
                            key={item.type}
                            type="button"
                            onClick={() => {
                                onAdd(item.type);
                                setOpen(false);
                            }}
                            className="rounded-md px-3 py-2 text-left hover:bg-slate-100"
                        >
                            <span className="block text-sm font-medium text-slate-800">{item.label}</span>
                            <span className="block text-xs text-slate-500">{item.hint}</span>
                        </button>
                    ))}
                </div>
            )}
        </div>
    );
}

export default function BlockEditor({ blocks, onChange }: { blocks: Block[]; onChange: (blocks: Block[]) => void }) {
    const [picking, setPicking] = useState<string | null>(null);

    const update = (index: number, block: Block) => onChange(blocks.map((item, i) => (i === index ? block : item)));
    const remove = (index: number) => onChange(blocks.filter((_, i) => i !== index));
    const insert = (index: number, type: BlockType) => {
        const next = [...blocks];
        next.splice(index, 0, blankBlock(type));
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
                    This content is empty. Add your first block below.
                </p>
            )}

            {blocks.map((block, index) => (
                <div key={block.id} className="group rounded-lg border border-slate-200 bg-white shadow-sm">
                    <div className="flex items-center justify-between gap-2 border-b border-slate-100 px-3 py-1.5">
                        <span className="text-xs font-semibold tracking-wide text-slate-500 uppercase">
                            {block.type}
                        </span>
                        <div className="flex items-center gap-1 text-xs">
                            <Button
                                variant="ghost"
                                className="px-2 py-1"
                                aria-label="Move up"
                                disabled={index === 0}
                                onClick={() => move(index, -1)}
                            >
                                ↑
                            </Button>
                            <Button
                                variant="ghost"
                                className="px-2 py-1"
                                aria-label="Move down"
                                disabled={index === blocks.length - 1}
                                onClick={() => move(index, 1)}
                            >
                                ↓
                            </Button>
                            <Button
                                variant="ghost"
                                className="px-2 py-1 text-red-600"
                                aria-label="Delete block"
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
