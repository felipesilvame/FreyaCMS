import { columnGrid } from '@/components/BlockRenderer';
import BlockList from '@/components/editor/BlockList';
import { cn } from '@/lib/utils';
import type { ColumnsBlock } from '@/types';

export default function ColumnsCanvas({ block }: { block: ColumnsBlock }) {
    return (
        <div className={cn(columnGrid[block.columns.length] ?? columnGrid[1], 'py-1')}>
            {block.columns.map((column) => (
                <BlockList key={column.id} container={column.id} blocks={column.blocks} />
            ))}
        </div>
    );
}
