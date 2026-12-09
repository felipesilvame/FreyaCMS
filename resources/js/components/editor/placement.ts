import type { CollisionDetection } from '@dnd-kit/core';
import type { DragItem, DropData, NewBlock, Target } from '@/components/editor/context';
import { type Location, ROOT, columnsOwning, find, locate } from '@/components/editor/tree';
import type { Block } from '@/types';

export interface Pointer {
    x: number;
    y: number;
}

/**
 * Picks the smallest droppable under the pointer, so a block inside a column wins over the column around it. Rects
 * are read live because the page scrolls while dragging, which leaves dnd-kit's cached measurements behind.
 */
export function innermost(pointer: { current: Pointer | null }, hit: { current: DOMRect | null }): CollisionDetection {
    return ({ droppableContainers }) => {
        const position = pointer.current;
        if (!position) return [];

        const hits = droppableContainers
            .flatMap((container) => {
                const rect = container.node.current?.getBoundingClientRect();
                if (!rect) return [];
                const inside =
                    position.x >= rect.left &&
                    position.x <= rect.right &&
                    position.y >= rect.top &&
                    position.y <= rect.bottom;
                return inside
                    ? [
                          {
                              id: container.id,
                              rect,
                              data: { droppableContainer: container, value: rect.width * rect.height },
                          },
                      ]
                    : [];
            })
            .sort((a, b) => a.data.value - b.data.value);

        hit.current = hits[0]?.rect ?? null;
        return hits.map(({ id, data }) => ({ id, data }));
    };
}

function isColumns(blocks: Block[], item: DragItem): boolean {
    return item.kind === 'new' ? item.type === 'columns' : find(blocks, item.id)?.type === 'columns';
}

export function lengthOf(blocks: Block[], container: string): number {
    if (container === ROOT) return blocks.length;
    return columnsOwning(blocks, container)?.columns.find((column) => column.id === container)?.blocks.length ?? 0;
}

export function dropTarget(
    blocks: Block[],
    item: DragItem,
    over: DropData,
    rect: { top: number; height: number },
    y: number,
): Target | null {
    if (over.kind === 'container') {
        if (over.container !== ROOT && isColumns(blocks, item)) return null;
        return { at: { container: over.container, index: lengthOf(blocks, over.container) }, marker: over };
    }

    if (item.kind === 'block' && item.id === over.id) return null;

    const edge = y > rect.top + rect.height / 2 ? 'after' : 'before';
    let block = over.id;
    let at = locate(blocks, over.id);
    if (!at) return null;

    // Columns can't nest, so dropping one inside a column places it beside that columns block instead...
    if (at.container !== ROOT && isColumns(blocks, item)) {
        const owner = columnsOwning(blocks, at.container);
        if (!owner || (item.kind === 'block' && owner.id === item.id)) return null;
        block = owner.id;
        at = locate(blocks, owner.id);
        if (!at) return null;
    }

    return {
        at: { container: at.container, index: at.index + (edge === 'after' ? 1 : 0) },
        marker: { block, edge },
    };
}

/** Where a block added from the inserter goes: after the selected block, or at the end of the page. */
export function insertionPoint(blocks: Block[], selected: string | null, type: NewBlock): Location {
    const at = selected ? locate(blocks, selected) : null;
    if (!at) return { container: ROOT, index: blocks.length };

    if (type === 'columns' && at.container !== ROOT) {
        const owner = columnsOwning(blocks, at.container);
        const ownerAt = owner ? locate(blocks, owner.id) : null;
        return ownerAt ? { container: ROOT, index: ownerAt.index + 1 } : { container: ROOT, index: blocks.length };
    }

    return { container: at.container, index: at.index + 1 };
}
