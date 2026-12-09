import { createContext, useContext } from 'react';
import type { BuiltinBlockType } from '@/components/editor/blocks';
import type { Location } from '@/components/editor/tree';
import type { Block, PluginBlockType } from '@/types';

/** What the inserter adds: one of the built-in block types, or a block type a plugin offers. */
export type NewBlock = BuiltinBlockType | PluginBlockType;

export type DragItem = { kind: 'new'; type: NewBlock } | { kind: 'block'; id: string };
export type DropData = { kind: 'block'; id: string } | { kind: 'container'; container: string };

export interface Target {
    at: Location;
    /** Where the drop line is drawn: on an edge of a block, or at the end of a container. */
    marker: { block: string; edge: 'before' | 'after' } | { container: string };
}

export interface EditorApi {
    blocks: Block[];
    selected: string | null;
    target: Target | null;
    dragging: boolean;
    select: (id: string | null) => void;
    change: (block: Block) => void;
    insert: (type: NewBlock, at: Location) => void;
    /** The built-in block types on offer. */
    types: BuiltinBlockType[];
    /** The block types the enabled plugins add. */
    plugins: PluginBlockType[];
    remove: (id: string) => void;
    duplicate: (id: string) => void;
    nudge: (id: string, direction: -1 | 1) => void;
    pickImage: (id: string) => void;
    /** Hands the caret to a block once, right after it was added. */
    takeFocus: (id: string) => boolean;
}

export const EditorContext = createContext<EditorApi | null>(null);

export function useEditor(): EditorApi {
    const editor = useContext(EditorContext);
    if (!editor) throw new Error('useEditor must be used inside the block editor.');
    return editor;
}
