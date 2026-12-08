import { type ReactNode, useEffect, useRef, useState } from 'react';
import { useI18n } from '@/i18n';
import type { MessageKey } from '@/i18n';
import { cn } from '@/lib/utils';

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
 * A contentEditable field for rich text, edited in place on the canvas. It is uncontrolled on purpose: pushing React
 * state back into the element on every keystroke would reset the caret. Selects and the color picker take focus
 * away, so the last selection inside the field is remembered and restored before each command runs.
 */
export default function RichText({
    html,
    onChange,
    placeholder,
    showToolbar,
}: {
    html: string;
    onChange: (html: string) => void;
    placeholder?: string;
    showToolbar: boolean;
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
            {showToolbar && (
                <div
                    className="editor-chrome sticky top-30 z-10 mb-2 flex flex-wrap items-center gap-1 rounded-md border border-slate-200 bg-white p-1 text-xs text-slate-800 shadow-md"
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
                        <ToolButton
                            label={t('editor.apply_color')}
                            onClick={() => exec('foreColor', color, { css: true })}
                        >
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
            )}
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
                className="rich-text min-h-[1.75em] whitespace-pre-wrap outline-none"
            />
        </div>
    );
}
