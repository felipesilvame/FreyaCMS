import PluginHtml from '@/components/PluginHtml';
import { useI18n } from '@/i18n';
import { cn } from '@/lib/utils';
import type { Block, ButtonVariant, ColumnLayout, ColumnsBlock } from '@/types';

const buttonVariants: Record<ButtonVariant, string> = {
    primary: 'border-transparent bg-accent text-white',
    secondary: 'border-transparent bg-slate-800 text-white',
    outline: 'border-accent bg-transparent text-accent',
    ghost: 'border-transparent bg-transparent text-accent hover:bg-slate-100',
};

function Heading({ level, children }: { level: number; children: string }) {
    switch (Math.min(Math.max(level, 2), 4)) {
        case 2:
            return <h2>{children}</h2>;
        case 3:
            return <h3>{children}</h3>;
        default:
            return <h4>{children}</h4>;
    }
}

const hasBlockMarkup = /<(p|h[2-4]|ul|ol|blockquote)[\s>]/i;

/**
 * Columns stack on narrow screens. Container queries let the editor's device preview stack them too. Uneven three-column
 * layouts skip the two-column step, where their widths would no longer read as intended.
 */
const layoutGrid: Record<ColumnLayout, string> = {
    '1-1': '@xl:grid-cols-2',
    '1-2': '@xl:grid-cols-[1fr_2fr]',
    '2-1': '@xl:grid-cols-[2fr_1fr]',
    '1-1-1': '@xl:grid-cols-2 @3xl:grid-cols-3',
    '1-2-1': '@3xl:grid-cols-[1fr_2fr_1fr]',
    '2-1-1': '@3xl:grid-cols-[2fr_1fr_1fr]',
    '1-1-2': '@3xl:grid-cols-[1fr_1fr_2fr]',
};

const equalLayouts: Record<number, ColumnLayout> = { 2: '1-1', 3: '1-1-1' };

/** The layout a columns block is drawn with, or null for a single column. */
export function columnLayoutOf(block: ColumnsBlock): ColumnLayout | null {
    const count = block.columns.length;
    if (block.layout && block.layout.split('-').length === count) return block.layout;
    return equalLayouts[count] ?? null;
}

export function columnGrid(block: ColumnsBlock): string {
    const layout = columnLayoutOf(block);
    return cn('grid grid-cols-1 gap-8', layout && layoutGrid[layout]);
}

/**
 * Renders sanitized blocks as semantic HTML. The server strips unsafe markup before it is ever stored.
 * Only the public site passes `interactive`: there a plugin's forms work, and everywhere else they do nothing.
 */
export default function BlockRenderer({ blocks, interactive = false }: { blocks: Block[]; interactive?: boolean }) {
    return (
        <div className="prose-blocks @container">
            {blocks.map((block) => (
                <RenderedBlock key={block.id} block={block} interactive={interactive} />
            ))}
        </div>
    );
}

export function RenderedBlock({ block, interactive = false }: { block: Block; interactive?: boolean }) {
    const { t } = useI18n();

    switch (block.type) {
        case 'paragraph':
            // A <p> cannot contain lists, headings, or quotes, so formatted text gets a <div> instead.
            return hasBlockMarkup.test(block.html) ? (
                <div className="rich-text" dangerouslySetInnerHTML={{ __html: block.html }} />
            ) : (
                <p dangerouslySetInnerHTML={{ __html: block.html }} />
            );
        case 'heading':
            return <Heading level={block.level}>{block.text}</Heading>;
        case 'image':
            return (
                <figure>
                    <img src={block.url} alt={block.alt} loading="lazy" />
                    {block.caption && <figcaption>{block.caption}</figcaption>}
                </figure>
            );
        case 'quote':
            return (
                <blockquote>
                    <p>{block.text}</p>
                    {block.cite && <cite>— {block.cite}</cite>}
                </blockquote>
            );
        case 'list':
            return block.ordered ? (
                <ol>
                    {block.items.map((item, index) => (
                        <li key={index} dangerouslySetInnerHTML={{ __html: item }} />
                    ))}
                </ol>
            ) : (
                <ul>
                    {block.items.map((item, index) => (
                        <li key={index} dangerouslySetInnerHTML={{ __html: item }} />
                    ))}
                </ul>
            );
        case 'code':
            return (
                <pre data-language={block.language || undefined}>
                    <code>{block.code}</code>
                </pre>
            );
        case 'embed':
            return (
                <div className="embed">
                    <iframe
                        src={block.url}
                        title={t('site.embedded_video')}
                        loading="lazy"
                        allowFullScreen
                        allow="autoplay; encrypted-media; picture-in-picture"
                    />
                </div>
            );
        case 'html':
            return <div dangerouslySetInnerHTML={{ __html: block.html }} />;
        case 'button':
            return (
                <div
                    className={cn(
                        'my-4 flex',
                        block.align === 'center' && 'justify-center',
                        block.align === 'right' && 'justify-end',
                    )}
                >
                    <a
                        href={block.url}
                        className={cn(
                            'inline-flex items-center justify-center rounded-md border px-5 py-2.5 font-medium no-underline hover:opacity-90',
                            buttonVariants[block.variant ?? 'primary'],
                            block.full_width && 'w-full',
                        )}
                        style={{ textDecoration: 'none' }}
                    >
                        {block.text}
                    </a>
                </div>
            );
        case 'separator':
            return <hr />;
        case 'content':
            // Only a template's own preview gets this far: the server fills the slot everywhere else.
            return (
                <div className="my-6 rounded-md border border-dashed border-site-border p-6 text-center text-sm text-site-muted">
                    {t('editor.blocks.content.placeholder')}
                </div>
            );
        case 'plugin':
            // React hoists the stylesheet into <head> and loads each plugin's only once per page.
            return (
                <>
                    <link
                        rel="stylesheet"
                        href={`/plugins/${block.plugin}/style.css?v=${encodeURIComponent(block.version)}`}
                        precedence="default"
                    />
                    <PluginHtml
                        className={`plugin-block plugin-${block.plugin}`}
                        html={block.html}
                        inert={!interactive}
                    />
                </>
            );
        case 'columns':
            return (
                <div className={columnGrid(block)}>
                    {block.columns.map((column) => (
                        <div key={column.id} className="block-column min-w-0">
                            {column.blocks.map((inner) => (
                                <RenderedBlock key={inner.id} block={inner} interactive={interactive} />
                            ))}
                        </div>
                    ))}
                </div>
            );
        default:
            return null;
    }
}
