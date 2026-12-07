import { useI18n } from '@/i18n';
import { cn } from '@/lib/utils';
import type { Block, ButtonVariant } from '@/types';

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

/** Renders sanitized blocks as semantic HTML. The server strips unsafe markup before it is ever stored. */
export default function BlockRenderer({ blocks }: { blocks: Block[] }) {
    const { t } = useI18n();

    return (
        <div className="prose-blocks">
            {blocks.map((block) => {
                switch (block.type) {
                    case 'paragraph':
                        // A <p> cannot contain lists, headings, or quotes, so formatted text gets a <div> instead.
                        return hasBlockMarkup.test(block.html) ? (
                            <div
                                key={block.id}
                                className="rich-text"
                                dangerouslySetInnerHTML={{ __html: block.html }}
                            />
                        ) : (
                            <p key={block.id} dangerouslySetInnerHTML={{ __html: block.html }} />
                        );
                    case 'heading':
                        return (
                            <Heading key={block.id} level={block.level}>
                                {block.text}
                            </Heading>
                        );
                    case 'image':
                        return (
                            <figure key={block.id}>
                                <img src={block.url} alt={block.alt} loading="lazy" />
                                {block.caption && <figcaption>{block.caption}</figcaption>}
                            </figure>
                        );
                    case 'quote':
                        return (
                            <blockquote key={block.id}>
                                <p>{block.text}</p>
                                {block.cite && <cite>— {block.cite}</cite>}
                            </blockquote>
                        );
                    case 'list':
                        return block.ordered ? (
                            <ol key={block.id}>
                                {block.items.map((item, index) => (
                                    <li key={index} dangerouslySetInnerHTML={{ __html: item }} />
                                ))}
                            </ol>
                        ) : (
                            <ul key={block.id}>
                                {block.items.map((item, index) => (
                                    <li key={index} dangerouslySetInnerHTML={{ __html: item }} />
                                ))}
                            </ul>
                        );
                    case 'code':
                        return (
                            <pre key={block.id} data-language={block.language || undefined}>
                                <code>{block.code}</code>
                            </pre>
                        );
                    case 'embed':
                        return (
                            <div key={block.id} className="embed">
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
                        return <div key={block.id} dangerouslySetInnerHTML={{ __html: block.html }} />;
                    case 'button':
                        return (
                            <div
                                key={block.id}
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
                        return <hr key={block.id} />;
                    default:
                        return null;
                }
            })}
        </div>
    );
}
