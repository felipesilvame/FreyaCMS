import {
    type CollisionDetection,
    DndContext,
    type DragEndEvent,
    type DragMoveEvent,
    DragOverlay,
    type DragStartEvent,
    PointerSensor,
    useDraggable,
    useDroppable,
    useSensor,
    useSensors,
} from '@dnd-kit/core';
import { usePage } from '@inertiajs/react';
import { createContext, type ReactNode, useContext, useEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import BlockRenderer, { columnGrid } from '@/components/BlockRenderer';
import {
    BlockContent,
    BlockSettings,
    blankBlock,
    blankPluginBlock,
    blockIcons,
    blockTypes,
    templateBlockTypes,
    pluginTypeOf,
} from '@/components/editor/blocks';
import type { BuiltinBlockType } from '@/components/editor/blocks';
import {
    type Location,
    ROOT,
    columnsOwning,
    duplicateBlock,
    find,
    insertBlock,
    locate,
    moveBlock,
    removeBlock,
    updateBlock,
} from '@/components/editor/tree';
import { MediaPicker } from '@/components/MediaLibrary';
import { Button } from '@/components/ui';
import { useI18n } from '@/i18n';
import { siteFonts } from '@/layouts/SiteLayout';
import { cn, contentWidth, mediaUrl } from '@/lib/utils';
import type { Block, ColumnsBlock, Media, PageLayout, PluginBlockType, SharedProps } from '@/types';

type Device = 'desktop' | 'tablet' | 'mobile';
type Mode = 'edit' | 'preview';

const deviceWidths: Record<Device, string> = {
    desktop: '100%',
    tablet: '768px',
    mobile: '390px',
};

/** What the inserter adds: one of the built-in block types, or a block type a plugin offers. */
type NewBlock = BuiltinBlockType | PluginBlockType;

type DragItem = { kind: 'new'; type: NewBlock } | { kind: 'block'; id: string };
type DropData = { kind: 'block'; id: string } | { kind: 'container'; container: string };

interface Target {
    at: Location;
    /** Where the drop line is drawn: on an edge of a block, or at the end of a container. */
    marker: { block: string; edge: 'before' | 'after' } | { container: string };
}

interface EditorApi {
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

const EditorContext = createContext<EditorApi | null>(null);

function useEditor(): EditorApi {
    const editor = useContext(EditorContext);
    if (!editor) throw new Error('useEditor must be used inside the block editor.');
    return editor;
}

interface Pointer {
    x: number;
    y: number;
}

/**
 * Picks the smallest droppable under the pointer, so a block inside a column wins over the column around it. Rects
 * are read live because the page scrolls while dragging, which leaves dnd-kit's cached measurements behind.
 */
function innermost(pointer: { current: Pointer | null }, hit: { current: DOMRect | null }): CollisionDetection {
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

function lengthOf(blocks: Block[], container: string): number {
    if (container === ROOT) return blocks.length;
    return columnsOwning(blocks, container)?.columns.find((column) => column.id === container)?.blocks.length ?? 0;
}

function dropTarget(blocks: Block[], item: DragItem, over: DropData, rect: { top: number; height: number }, y: number) {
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
    } satisfies Target;
}

/** Where a block added from the inserter goes: after the selected block, or at the end of the page. */
function insertionPoint(blocks: Block[], selected: string | null, type: NewBlock): Location {
    const at = selected ? locate(blocks, selected) : null;
    if (!at) return { container: ROOT, index: blocks.length };

    if (type === 'columns' && at.container !== ROOT) {
        const owner = columnsOwning(blocks, at.container);
        const ownerAt = owner ? locate(blocks, owner.id) : null;
        return ownerAt ? { container: ROOT, index: ownerAt.index + 1 } : { container: ROOT, index: blocks.length };
    }

    return { container: at.container, index: at.index + 1 };
}

export default function BlockEditor({
    blocks,
    onChange,
    layout,
    title,
    inspector,
    pluginBlocks = [],
    template = false,
}: {
    blocks: Block[];
    pluginBlocks?: PluginBlockType[];
    onChange: (blocks: Block[]) => void;
    layout?: PageLayout;
    title?: string;
    inspector?: HTMLElement | null;
    /** Whether the document is a template, which may hold the content block. */
    template?: boolean;
}) {
    const { t } = useI18n();
    const { site, menus } = usePage<SharedProps>().props;
    const [selected, setSelected] = useState<string | null>(null);
    const [mode, setMode] = useState<Mode>('edit');
    const [device, setDevice] = useState<Device>('desktop');
    const [picking, setPicking] = useState<string | null>(null);
    const [dragging, setDragging] = useState<DragItem | null>(null);
    const [target, setTarget] = useState<Target | null>(null);
    const [inserterOpen, setInserterOpen] = useState(false);
    const fresh = useRef<string | null>(null);
    const pointer = useRef<Pointer | null>(null);
    const hit = useRef<DOMRect | null>(null);
    const collisions = useMemo(() => innermost(pointer, hit), []);

    useEffect(() => {
        const track = (event: PointerEvent) => {
            pointer.current = { x: event.clientX, y: event.clientY };
        };
        window.addEventListener('pointermove', track, { capture: true });
        window.addEventListener('pointerdown', track, { capture: true });
        return () => {
            window.removeEventListener('pointermove', track, { capture: true });
            window.removeEventListener('pointerdown', track, { capture: true });
        };
    }, []);

    const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 6 } }));

    const api = useMemo<EditorApi>(
        () => ({
            blocks,
            selected,
            target,
            dragging: dragging !== null,
            select: setSelected,
            types: template ? templateBlockTypes : blockTypes,
            plugins: pluginBlocks,
            change: (block) => onChange(updateBlock(blocks, block.id, block)),
            insert: (type, at) => {
                const block =
                    typeof type === 'string' ? blankBlock(type, t('editor.button_default')) : blankPluginBlock(type);
                const focusable = block.type === 'columns' ? block.columns[0].blocks[0] : block;
                fresh.current = focusable?.id ?? null;
                onChange(insertBlock(blocks, at, block));
                setSelected(focusable?.id ?? block.id);
            },
            remove: (id) => {
                onChange(removeBlock(blocks, id));
                setSelected(null);
            },
            duplicate: (id) => onChange(duplicateBlock(blocks, id)),
            nudge: (id, direction) => {
                const at = locate(blocks, id);
                if (!at) return;
                const index = at.index + (direction === 1 ? 2 : -1);
                if (index < 0 || index > lengthOf(blocks, at.container)) return;
                onChange(moveBlock(blocks, id, { container: at.container, index }));
            },
            pickImage: setPicking,
            takeFocus: (id) => {
                if (fresh.current !== id) return false;
                fresh.current = null;
                return true;
            },
        }),
        [blocks, selected, target, dragging, onChange, t, pluginBlocks, template],
    );

    useEffect(() => {
        if (selected && !find(blocks, selected)) setSelected(null);
    }, [blocks, selected]);

    useEffect(() => {
        const escape = (event: KeyboardEvent) => event.key === 'Escape' && setSelected(null);
        document.addEventListener('keydown', escape);
        return () => document.removeEventListener('keydown', escape);
    }, []);

    const dragStart = (event: DragStartEvent) => setDragging(event.active.data.current as DragItem);

    const targetOf = (event: DragMoveEvent | DragEndEvent): Target | null => {
        const item = event.active.data.current as DragItem | undefined;
        const over = event.over?.data.current as DropData | undefined;
        if (!item || !over || !hit.current || !pointer.current) return null;

        return dropTarget(blocks, item, over, hit.current, pointer.current.y);
    };

    const dragMove = (event: DragMoveEvent) => setTarget(targetOf(event));

    const dragEnd = (event: DragEndEvent) => {
        const item = event.active.data.current as DragItem | undefined;
        const target = targetOf(event);

        if (item && target) {
            if (item.kind === 'new') {
                api.insert(item.type, target.at);
            } else {
                onChange(moveBlock(blocks, item.id, target.at));
                setSelected(item.id);
            }
        }

        setDragging(null);
        setTarget(null);
    };

    const picked = (media: Media) => {
        const block = picking ? find(blocks, picking) : null;

        if (block?.type === 'image') {
            api.change({
                ...block,
                media_id: media.id,
                url: mediaUrl(media),
                alt: block.alt || (media.alt ?? ''),
                caption: block.caption || (media.caption ?? ''),
            });
        }

        setPicking(null);
    };

    const selectedBlock = selected ? find(blocks, selected) : null;
    const primaryMenu = menus.primary ?? [];

    const settings = (
        <Inspector
            block={selectedBlock}
            onChange={api.change}
            onPickImage={() => selectedBlock && setPicking(selectedBlock.id)}
        />
    );

    return (
        <EditorContext.Provider value={api}>
            <DndContext
                sensors={sensors}
                collisionDetection={collisions}
                accessibility={{ restoreFocus: false }}
                onDragStart={dragStart}
                onDragMove={dragMove}
                onDragEnd={dragEnd}
                onDragCancel={() => {
                    setDragging(null);
                    setTarget(null);
                }}
            >
                <div className="flex flex-col gap-3">
                    <div className="sticky top-16 z-20 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-slate-200 bg-white/95 px-2 py-1.5 shadow-sm backdrop-blur">
                        <div className="flex items-center gap-2">
                            <Button
                                variant={inserterOpen ? 'primary' : 'secondary'}
                                className="px-2.5 py-1"
                                onClick={() => setInserterOpen((open) => !open)}
                                aria-expanded={inserterOpen}
                                disabled={mode === 'preview'}
                            >
                                + {t('editor.add_block')}
                            </Button>
                            {selectedBlock && mode === 'edit' && <SelectionToolbar block={selectedBlock} />}
                        </div>
                        <div className="flex items-center gap-2">
                            <Segmented
                                label={t('editor.device')}
                                value={device}
                                onChange={setDevice}
                                options={[
                                    { value: 'desktop', label: t('editor.devices.desktop') },
                                    { value: 'tablet', label: t('editor.devices.tablet') },
                                    { value: 'mobile', label: t('editor.devices.mobile') },
                                ]}
                            />
                            <Segmented
                                label={t('editor.mode')}
                                value={mode}
                                onChange={(next) => {
                                    setMode(next);
                                    if (next === 'preview') setSelected(null);
                                }}
                                options={[
                                    { value: 'edit', label: t('editor.modes.edit') },
                                    { value: 'preview', label: t('editor.modes.preview') },
                                ]}
                            />
                        </div>
                        {inserterOpen && mode === 'edit' && (
                            <div className="w-full border-t border-slate-100 pt-2">
                                <p className="mb-1.5 text-xs text-slate-500">{t('editor.inserter_hint')}</p>
                                <div className="grid grid-cols-3 gap-1 sm:grid-cols-4 xl:grid-cols-6">
                                    {api.types.map((type) => (
                                        <PaletteItem
                                            key={type}
                                            type={type}
                                            onAdd={() => api.insert(type, insertionPoint(blocks, selected, type))}
                                        />
                                    ))}
                                </div>
                                {pluginBlocks.length > 0 && (
                                    <>
                                        <p className="mt-2 mb-1.5 text-xs text-slate-500">{t('editor.plugin.group')}</p>
                                        <div className="grid grid-cols-3 gap-1 sm:grid-cols-4 xl:grid-cols-6">
                                            {pluginBlocks.map((type) => (
                                                <PaletteItem
                                                    key={`${type.plugin}:${type.type}`}
                                                    type={type}
                                                    onAdd={() =>
                                                        api.insert(type, insertionPoint(blocks, selected, type))
                                                    }
                                                />
                                            ))}
                                        </div>
                                    </>
                                )}
                            </div>
                        )}
                    </div>

                    <div className="overflow-x-auto rounded-lg bg-slate-100 p-3">
                        <div
                            data-theme={site.theme}
                            style={
                                {
                                    '--accent': site.accent_color,
                                    maxWidth: deviceWidths[device],
                                } as React.CSSProperties
                            }
                            className={cn(
                                'mx-auto min-h-96 rounded-md bg-site-bg text-site-fg shadow-sm ring-1 ring-slate-200 transition-[max-width] duration-300',
                                siteFonts[site.font] ?? 'font-sans',
                            )}
                            onMouseDown={(event) => event.target === event.currentTarget && setSelected(null)}
                        >
                            {layout && (layout.show_header || layout.show_navigation) && (
                                <div className="pointer-events-none flex items-center justify-between gap-4 border-b border-site-border px-5 py-3 text-sm select-none">
                                    {layout.show_header && <span className="font-semibold">{site.site_title}</span>}
                                    {layout.show_navigation && (
                                        <span className="flex gap-3 text-site-muted">
                                            {(primaryMenu.length > 0
                                                ? primaryMenu.map((node) => node.label)
                                                : [t('editor.menu_placeholder')]
                                            )
                                                .slice(0, 5)
                                                .map((label, index) => (
                                                    <span key={index}>{label}</span>
                                                ))}
                                        </span>
                                    )}
                                </div>
                            )}

                            <div
                                className={cn(
                                    'mx-auto w-full px-8 py-12',
                                    layout ? contentWidth(layout, site.theme) : 'max-w-2xl',
                                )}
                                onMouseDown={(event) => event.target === event.currentTarget && setSelected(null)}
                            >
                                {title !== undefined && (layout?.show_title ?? true) && (
                                    <h1 className="mb-8 text-4xl leading-tight font-semibold tracking-tight">
                                        {title || <span className="text-site-muted">{t('editor.untitled')}</span>}
                                    </h1>
                                )}

                                {mode === 'preview' ? (
                                    <BlockRenderer blocks={blocks} />
                                ) : (
                                    <div className="prose-blocks @container">
                                        <BlockList container={ROOT} blocks={blocks} />
                                    </div>
                                )}
                            </div>

                            {layout?.show_footer && (
                                <div className="pointer-events-none border-t border-site-border px-5 py-4 text-xs text-site-muted select-none">
                                    {site.footer_text || `© ${new Date().getFullYear()} ${site.site_title}`}
                                </div>
                            )}
                        </div>
                    </div>
                </div>

                <DragOverlay dropAnimation={null}>
                    {dragging && <DragChip blocks={blocks} item={dragging} />}
                </DragOverlay>
            </DndContext>

            {inspector ? createPortal(settings, inspector) : settings}

            {picking && <MediaPicker kind="image" onPick={picked} onClose={() => setPicking(null)} />}
        </EditorContext.Provider>
    );
}

function Segmented<T extends string>({
    label,
    value,
    onChange,
    options,
}: {
    label: string;
    value: T;
    onChange: (value: T) => void;
    options: { value: T; label: string }[];
}) {
    return (
        <div role="group" aria-label={label} className="flex rounded-md border border-slate-200 p-0.5 text-xs">
            {options.map((option) => (
                <button
                    key={option.value}
                    type="button"
                    aria-pressed={value === option.value}
                    onClick={() => onChange(option.value)}
                    className={cn(
                        'rounded px-2 py-1 font-medium',
                        value === option.value ? 'bg-slate-900 text-white' : 'text-slate-600 hover:bg-slate-100',
                    )}
                >
                    {option.label}
                </button>
            ))}
        </div>
    );
}

/** The icon, name and description the inserter shows for a block type. */
function useBlockNames() {
    const { t } = useI18n();
    const { plugins } = useEditor();

    const ofType = (type: NewBlock) =>
        typeof type === 'string'
            ? { icon: blockIcons[type], label: t(`editor.blocks.${type}.label`), hint: t(`editor.blocks.${type}.hint`) }
            : { icon: blockIcons.plugin, label: type.label, hint: type.hint || type.plugin_name };

    const ofBlock = (block: Block) => {
        if (block.type !== 'plugin') return ofType(block.type);

        const type = pluginTypeOf(block, plugins);
        return type ? ofType(type) : { icon: blockIcons.plugin, label: block.block, hint: '' };
    };

    return { ofType, ofBlock };
}

function PaletteItem({ type, onAdd }: { type: NewBlock; onAdd: () => void }) {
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

function DragChip({ blocks, item }: { blocks: Block[]; item: DragItem }) {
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

function DropLine({ className }: { className?: string }) {
    return (
        <span
            aria-hidden
            className={cn('pointer-events-none absolute inset-x-0 z-10 h-1 rounded bg-blue-500', className)}
        />
    );
}

/** A list of blocks that can receive drops: the page itself, or one column. */
function BlockList({ container, blocks }: { container: string; blocks: Block[] }) {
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

function Appender({ container, index }: { container: string; index: number }) {
    const { t } = useI18n();
    const editor = useEditor();
    const [open, setOpen] = useState(false);
    const names = useBlockNames();
    const builtin = container === ROOT ? editor.types : editor.types.filter((type) => type !== 'columns');
    const types: NewBlock[] = [...builtin, ...editor.plugins];

    return (
        <div className={cn('editor-chrome relative flex justify-center', editor.dragging && 'invisible')}>
            <button
                type="button"
                onClick={() => setOpen((value) => !value)}
                className="flex size-7 items-center justify-center rounded-full border border-slate-300 bg-white text-base leading-none text-slate-500 shadow-sm hover:border-slate-900 hover:text-slate-900"
                aria-label={t('editor.add_block')}
                aria-expanded={open}
            >
                +
            </button>
            {open && (
                <div className="absolute top-full z-30 mt-2 grid w-72 grid-cols-2 gap-1 rounded-lg border border-slate-200 bg-white p-2 text-slate-800 shadow-xl">
                    {types.map((type) => (
                        <button
                            key={typeof type === 'string' ? type : `${type.plugin}:${type.type}`}
                            type="button"
                            onClick={() => {
                                editor.insert(type, { container, index });
                                setOpen(false);
                            }}
                            className="flex items-center gap-2 rounded-md px-2 py-1.5 text-left text-xs hover:bg-slate-100"
                        >
                            <span aria-hidden className="w-5 text-center font-mono text-slate-500">
                                {names.ofType(type).icon}
                            </span>
                            <span className="font-medium">{names.ofType(type).label}</span>
                        </button>
                    ))}
                </div>
            )}
        </div>
    );
}

function CanvasBlock({ block }: { block: Block }) {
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

function SelectionToolbar({ block }: { block: Block }) {
    const { t } = useI18n();
    const editor = useEditor();
    const names = useBlockNames().ofBlock(block);

    return (
        <div
            role="toolbar"
            aria-label={t('editor.block_toolbar')}
            className="flex items-center gap-0.5 rounded-md border border-slate-200 p-0.5 text-xs text-slate-700"
        >
            <span className="px-1.5 font-semibold">
                <span aria-hidden className="mr-1 font-mono text-slate-500">
                    {names.icon}
                </span>
                {names.label}
            </span>
            <ToolbarButton label={t('common.move_up')} onClick={() => editor.nudge(block.id, -1)}>
                ↑
            </ToolbarButton>
            <ToolbarButton label={t('common.move_down')} onClick={() => editor.nudge(block.id, 1)}>
                ↓
            </ToolbarButton>
            <ToolbarButton label={t('editor.duplicate')} onClick={() => editor.duplicate(block.id)}>
                ⧉
            </ToolbarButton>
            <ToolbarButton
                label={t('editor.delete_block')}
                onClick={() => editor.remove(block.id)}
                className="text-red-600"
            >
                ✕
            </ToolbarButton>
        </div>
    );
}

function ToolbarButton({
    label,
    onClick,
    className,
    children,
}: {
    label: string;
    onClick: () => void;
    className?: string;
    children: ReactNode;
}) {
    return (
        <button
            type="button"
            aria-label={label}
            title={label}
            onClick={(event) => {
                event.stopPropagation();
                onClick();
            }}
            className={cn('rounded px-1.5 py-1 hover:bg-slate-100', className)}
        >
            {children}
        </button>
    );
}

function ColumnsCanvas({ block }: { block: ColumnsBlock }) {
    return (
        <div className={cn(columnGrid[block.columns.length] ?? columnGrid[1], 'py-1')}>
            {block.columns.map((column) => (
                <BlockList key={column.id} container={column.id} blocks={column.blocks} />
            ))}
        </div>
    );
}

function Inspector({
    block,
    onChange,
    onPickImage,
}: {
    block: Block | null;
    onChange: (block: Block) => void;
    onPickImage: () => void;
}) {
    const { t } = useI18n();
    const editor = useEditor();
    const names = useBlockNames();

    if (!block) {
        return (
            <section className="rounded-lg border border-dashed border-slate-300 p-4 text-xs text-slate-500">
                {t('editor.inspector_empty')}
            </section>
        );
    }

    const at = locate(editor.blocks, block.id);
    const parent = at && at.container !== ROOT ? columnsOwning(editor.blocks, at.container) : null;

    return (
        <section className="rounded-lg border border-blue-200 bg-white shadow-sm">
            <header className="flex items-center justify-between gap-2 border-b border-slate-200 px-4 py-3">
                <h2 className="flex items-center gap-2 text-sm font-semibold text-slate-800">
                    <span aria-hidden className="font-mono text-slate-500">
                        {names.ofBlock(block).icon}
                    </span>
                    {names.ofBlock(block).label}
                </h2>
                {parent && (
                    <button
                        type="button"
                        onClick={() => editor.select(parent.id)}
                        className="text-xs text-blue-600 hover:underline"
                    >
                        {t('editor.select_parent')}
                    </button>
                )}
            </header>
            <div className="flex flex-col gap-4 p-4">
                <BlockSettings block={block} onChange={onChange} onPickImage={onPickImage} plugins={editor.plugins} />
                <div className="flex gap-2 border-t border-slate-100 pt-3">
                    <Button
                        variant="secondary"
                        className="flex-1 px-2 py-1 text-xs"
                        onClick={() => editor.duplicate(block.id)}
                    >
                        {t('editor.duplicate')}
                    </Button>
                    <Button
                        variant="danger"
                        className="flex-1 px-2 py-1 text-xs"
                        onClick={() => editor.remove(block.id)}
                    >
                        {t('editor.delete_block')}
                    </Button>
                </div>
            </div>
        </section>
    );
}
