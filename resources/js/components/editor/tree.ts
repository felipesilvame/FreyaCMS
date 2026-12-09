import { newId } from '@/lib/utils';
import type { Block, ColumnLayout, ColumnsBlock, ContentBlock } from '@/types';

/** The top-level list of blocks. Every other container is a column, named by its id. */
export const ROOT = 'root';

export const MAX_COLUMNS = 3;

export interface Location {
    container: string;
    index: number;
}

function mapContainers(blocks: Block[], fn: (container: string, list: Block[]) => Block[]): Block[] {
    const nested = blocks.map((block) =>
        block.type === 'columns'
            ? {
                  ...block,
                  columns: block.columns.map((column) => ({
                      ...column,
                      blocks: fn(column.id, column.blocks) as ContentBlock[],
                  })),
              }
            : block,
    );

    return fn(ROOT, nested);
}

export function locate(blocks: Block[], id: string): Location | null {
    const index = blocks.findIndex((block) => block.id === id);
    if (index >= 0) return { container: ROOT, index };

    for (const block of blocks) {
        if (block.type !== 'columns') continue;

        for (const column of block.columns) {
            const inner = column.blocks.findIndex((child) => child.id === id);
            if (inner >= 0) return { container: column.id, index: inner };
        }
    }

    return null;
}

export function find(blocks: Block[], id: string): Block | null {
    for (const block of blocks) {
        if (block.id === id) return block;
        if (block.type !== 'columns') continue;

        for (const column of block.columns) {
            const child = column.blocks.find((inner) => inner.id === id);
            if (child) return child;
        }
    }

    return null;
}

/** The columns block that owns a column, so a drop inside a column can be redirected next to it. */
export function columnsOwning(blocks: Block[], container: string): ColumnsBlock | null {
    return (
        blocks.find(
            (block): block is ColumnsBlock =>
                block.type === 'columns' && block.columns.some((column) => column.id === container),
        ) ?? null
    );
}

export function updateBlock(blocks: Block[], id: string, next: Block): Block[] {
    return mapContainers(blocks, (_, list) => list.map((block) => (block.id === id ? next : block)));
}

export function removeBlock(blocks: Block[], id: string): Block[] {
    return mapContainers(blocks, (_, list) => list.filter((block) => block.id !== id));
}

export function insertBlock(blocks: Block[], at: Location, block: Block): Block[] {
    if (block.type === 'columns' && at.container !== ROOT) return blocks;

    return mapContainers(blocks, (container, list) => {
        if (container !== at.container) return list;

        const next = [...list];
        next.splice(Math.min(at.index, next.length), 0, block);
        return next;
    });
}

export function moveBlock(blocks: Block[], id: string, at: Location): Block[] {
    const block = find(blocks, id);
    const from = locate(blocks, id);
    if (!block || !from) return blocks;
    if (block.type === 'columns' && at.container !== ROOT) return blocks;

    const index = from.container === at.container && from.index < at.index ? at.index - 1 : at.index;
    if (from.container === at.container && from.index === index) return blocks;

    return insertBlock(removeBlock(blocks, id), { container: at.container, index }, block);
}

export function duplicateBlock(blocks: Block[], id: string): Block[] {
    const block = find(blocks, id);
    const at = locate(blocks, id);
    if (!block || !at) return blocks;

    return insertBlock(blocks, { container: at.container, index: at.index + 1 }, withFreshIds(block));
}

function withFreshIds(block: Block): Block {
    if (block.type !== 'columns') return { ...block, id: newId() };

    return {
        ...block,
        id: newId(),
        columns: block.columns.map((column) => ({
            id: newId(),
            blocks: column.blocks.map((child) => ({ ...child, id: newId() })),
        })),
    };
}

/** Null is a single column. Fewer columns fold the dropped columns' blocks into the last one left, so no content is lost. */
export function withColumnLayout(block: ColumnsBlock, layout: ColumnLayout | null): ColumnsBlock {
    const target = Math.min(layout ? layout.split('-').length : 1, MAX_COLUMNS);
    const { layout: _previous, ...rest } = block;
    const shaped = layout ? { ...rest, layout } : rest;

    if (target >= block.columns.length) {
        const added = Array.from({ length: target - block.columns.length }, () => ({ id: newId(), blocks: [] }));
        return { ...shaped, columns: [...block.columns, ...added] };
    }

    const kept = block.columns.slice(0, target);
    const folded = block.columns.slice(target).flatMap((column) => column.blocks);
    const last = kept[kept.length - 1];

    return {
        ...shaped,
        columns: [...kept.slice(0, -1), { ...last, blocks: [...last.blocks, ...folded] }],
    };
}
