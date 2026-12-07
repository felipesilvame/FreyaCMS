import type { Block } from '@/types';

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

/** Renders sanitized blocks as semantic HTML. The server strips unsafe markup before it is ever stored. */
export default function BlockRenderer({ blocks }: { blocks: Block[] }) {
    return (
        <div className="prose-blocks">
            {blocks.map((block) => {
                switch (block.type) {
                    case 'paragraph':
                        return <p key={block.id} dangerouslySetInnerHTML={{ __html: block.html }} />;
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
                                    title="Embedded video"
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
                            <p key={block.id}>
                                <a
                                    href={block.url}
                                    className="inline-flex items-center rounded-md bg-accent px-5 py-2.5 font-medium text-white no-underline hover:opacity-90"
                                    style={{ textDecoration: 'none' }}
                                >
                                    {block.text}
                                </a>
                            </p>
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
