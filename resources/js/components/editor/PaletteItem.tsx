import { useDraggable } from '@dnd-kit/core';
import type { DragItem, NewBlock } from '@/components/editor/context';
import { useBlockNames } from '@/components/editor/useBlockNames';
import { cn } from '@/lib/utils';

export default function PaletteItem({ type, onAdd }: { type: NewBlock; onAdd: () => void }) {
    const names = useBlockNames().ofType(type);
    const { setNodeRef, listeners, attributes, isDragging } = useDraggable({
        id: typeof type === 'string' ? `new:${type}` : `new:plugin:${type.plugin}:${type.type}`,
        data: { kind: 'new', type } satisfies DragItem,
    });

    return (
        <button
            ref={setNodeRef}
            type="button"
            {...listeners}
            {...attributes}
            onClick={onAdd}
            title={names.hint}
            className={cn(
                'flex cursor-grab items-center gap-2 rounded-md border border-slate-200 px-2 py-1.5 text-left text-xs hover:border-slate-400 hover:bg-slate-50 active:cursor-grabbing',
                isDragging && 'opacity-50',
            )}
        >
            <span aria-hidden className="w-5 text-center font-mono text-slate-500">
                {names.icon}
            </span>
            <span className="font-medium text-slate-800">{names.label}</span>
        </button>
    );
}
