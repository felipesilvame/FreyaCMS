import { useEffect, useRef, useState } from 'react';
import { MediaPicker } from '@/components/MediaLibrary';
import { Button, Field, Input, Select, Textarea, inputClass } from '@/components/ui';
import { cn, mediaUrl, newId } from '@/lib/utils';
import type { Block, BlockType, Media } from '@/types';

const blockTypes: { type: BlockType; label: string; hint: string }[] = [
    { type: 'paragraph', label: 'Paragraph', hint: 'Rich text' },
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
            return { type, id, text: 'Learn more', url: '' };
        case 'separator':
            return { type, id };
    }
}

/**
 * A contentEditable field for inline formatting. It is uncontrolled on purpose: pushing React state back
 * into the element on every keystroke would reset the caret.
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

    useEffect(() => {
        if (ref.current && ref.current.innerHTML !== html) {
            ref.current.innerHTML = html;
        }
    }, [html]);

    const exec = (command: string, value?: string) => {
        ref.current?.focus();
        document.execCommand(command, false, value);
        onChange(ref.current?.innerHTML ?? '');
    };

    const link = () => {
        const url = window.prompt('Link URL');
        if (url) exec('createLink', url);
    };

    return (
        <div>
            <div className="mb-1 flex gap-1 text-xs">
                <button
                    type="button"
                    className="rounded border border-slate-200 px-2 py-0.5 font-bold hover:bg-slate-100"
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={() => exec('bold')}
                >
                    B
                </button>
                <button
                    type="button"
                    className="rounded border border-slate-200 px-2 py-0.5 italic hover:bg-slate-100"
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={() => exec('italic')}
                >
                    I
                </button>
                <button
                    type="button"
                    className="rounded border border-slate-200 px-2 py-0.5 hover:bg-slate-100"
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={link}
                >
                    Link
                </button>
                <button
                    type="button"
                    className="rounded border border-slate-200 px-2 py-0.5 hover:bg-slate-100"
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={() => exec('unlink')}
                >
                    Unlink
                </button>
            </div>
            <div
                ref={ref}
                contentEditable
                suppressContentEditableWarning
                role="textbox"
                aria-multiline="true"
                data-placeholder={placeholder}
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
