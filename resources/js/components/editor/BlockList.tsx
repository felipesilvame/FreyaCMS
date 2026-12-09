import { useDroppable } from '@dnd-kit/core';
import Appender from '@/components/editor/Appender';
import CanvasBlock from '@/components/editor/CanvasBlock';
import { type DropData, useEditor } from '@/components/editor/context';
import DropLine from '@/components/editor/DropLine';
import { ROOT } from '@/components/editor/tree';
import { useI18n } from '@/i18n';
import { cn } from '@/lib/utils';
import type { Block } from '@/types';

/** A list of blocks that can receive drops: the page itself, or one column. */
export default function BlockList({ container, blocks }: { container: string; blocks: Block[] }) {
    const { t } = useI18n();
    const editor = useEditor();
    const { setNodeRef } = useDroppable({
        id: `container:${container}`,
        data: { kind: 'container', container } satisfies DropData,
    });

    const marked = editor.target && 'container' in editor.target.marker && editor.target.marker.container === container;
    const isRoot = container === ROOT;

    return (
        <div
            ref={setNodeRef}
            className={cn(
                'relative',
                isRoot
                    ? 'flex min-h-40 flex-col gap-[1.25em] pb-16'
                    : 'block-column flex min-h-24 min-w-0 flex-col gap-[1.25em] rounded-md p-2 outline-1 outline-slate-300 outline-dashed [&>*]:mt-0!',
            )}
        >
            {blocks.length === 0 && (
                <p className="editor-chrome py-4 text-center text-sm text-slate-400">
                    {isRoot ? t('editor.empty') : t('editor.empty_column')}
                </p>
            )}

            {blocks.map((block) => (
                <CanvasBlock key={block.id} block={block} />
            ))}

            <Appender container={container} index={blocks.length} />

            {marked && <DropLine className="bottom-0" />}
        </div>
    );
}
