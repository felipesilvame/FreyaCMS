import { useDraggable, useDroppable } from '@dnd-kit/core';
import { useEffect, useRef } from 'react';
import { BlockContent } from '@/components/editor/blocks';
import ColumnsCanvas from '@/components/editor/ColumnsCanvas';
import { type DragItem, type DropData, useEditor } from '@/components/editor/context';
import DropLine from '@/components/editor/DropLine';
import { useI18n } from '@/i18n';
import { cn } from '@/lib/utils';
import type { Block } from '@/types';

export default function CanvasBlock({ block }: { block: Block }) {
    const { t } = useI18n();
    const editor = useEditor();
    const drag = useDraggable({ id: `block:${block.id}`, data: { kind: 'block', id: block.id } satisfies DragItem });
    const drop = useDroppable({ id: `over:${block.id}`, data: { kind: 'block', id: block.id } satisfies DropData });

    const selected = editor.selected === block.id;
    const node = useRef<HTMLDivElement | null>(null);
    const marker = editor.target?.marker;

    useEffect(() => {
        if (!editor.takeFocus(block.id)) return;
        const field =
            node.current?.querySelector<HTMLElement>('[contenteditable]') ??
            node.current?.querySelector<HTMLElement>('textarea, input:not([type=color])');
        field?.focus();
    }, []);
    const edge = marker && 'block' in marker && marker.block === block.id ? marker.edge : null;

    return (
        <div
            ref={(element) => {
                node.current = element;
                drag.setNodeRef(element);
                drop.setNodeRef(element);
            }}
            onClick={(event) => {
                event.stopPropagation();
                editor.select(block.id);
            }}
            className={cn(
                'group/block relative rounded-sm outline-offset-4 transition-[outline-color]',
                selected
                    ? 'outline-2 outline-blue-500 outline-solid'
                    : 'outline-1 outline-transparent hover:outline-blue-300 hover:outline-solid',
                drag.isDragging && 'opacity-40',
            )}
        >
            {!editor.dragging && (
                <button
                    ref={drag.setActivatorNodeRef}
                    type="button"
                    {...drag.listeners}
                    {...drag.attributes}
                    aria-label={t('editor.drag')}
                    title={t('editor.drag')}
                    className={cn(
                        'editor-chrome absolute top-0 -left-7 cursor-grab rounded px-1 leading-7 text-slate-400 hover:bg-slate-100 hover:text-slate-700 active:cursor-grabbing',
                        selected ? 'block text-blue-500' : 'hidden group-hover/block:block',
                    )}
                >
                    ⠿
                </button>
            )}

            {block.type === 'columns' ? (
                <ColumnsCanvas block={block} />
            ) : (
                <BlockContent
                    block={block}
                    selected={selected}
                    onChange={editor.change}
                    onPickImage={() => editor.pickImage(block.id)}
                    plugins={editor.plugins}
                />
            )}

            {edge === 'before' && <DropLine className="-top-2.5" />}
            {edge === 'after' && <DropLine className="-bottom-2.5" />}
        </div>
    );
}
