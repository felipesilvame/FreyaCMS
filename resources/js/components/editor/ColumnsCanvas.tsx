import { columnGrid } from '@/components/BlockRenderer';
import BlockList from '@/components/editor/BlockList';
import ColumnLayoutPicker from '@/components/editor/ColumnLayoutPicker';
import { useEditor } from '@/components/editor/context';
import { columnsOwning, locate } from '@/components/editor/tree';
import { cn } from '@/lib/utils';
import type { ColumnsBlock } from '@/types';

export default function ColumnsCanvas({ block }: { block: ColumnsBlock }) {
    const editor = useEditor();
    const at = editor.selected ? locate(editor.blocks, editor.selected) : null;
    // A new columns block selects its first paragraph, so the layouts stay on offer while working inside it.
    const active =
        editor.selected === block.id || (at !== null && columnsOwning(editor.blocks, at.container)?.id === block.id);

    return (
        <>
            {active && !editor.dragging && (
                <ColumnLayoutPicker
                    block={block}
                    onChange={editor.change}
                    className="editor-chrome mb-2 justify-center"
                />
            )}
            <div className={cn(columnGrid(block), 'py-1')}>
                {block.columns.map((column) => (
                    <BlockList key={column.id} container={column.id} blocks={column.blocks} />
                ))}
            </div>
        </>
    );
}
