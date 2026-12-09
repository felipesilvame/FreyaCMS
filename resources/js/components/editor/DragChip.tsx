import type { DragItem } from '@/components/editor/context';
import { find } from '@/components/editor/tree';
import { useBlockNames } from '@/components/editor/useBlockNames';
import type { Block } from '@/types';

export default function DragChip({ blocks, item }: { blocks: Block[]; item: DragItem }) {
    const names = useBlockNames();
    const dragged = item.kind === 'block' ? find(blocks, item.id) : null;
    const { icon, label } =
        item.kind === 'new' ? names.ofType(item.type) : dragged ? names.ofBlock(dragged) : names.ofType('paragraph');

    return (
        <span className="inline-flex items-center gap-2 rounded-md bg-slate-900 px-3 py-1.5 text-xs font-medium text-white shadow-lg">
            <span aria-hidden className="font-mono">
                {icon}
            </span>
            {label}
        </span>
    );
}
