import {
    DndContext,
    type DragEndEvent,
    type DragMoveEvent,
    DragOverlay,
    type DragStartEvent,
    PointerSensor,
    useSensor,
    useSensors,
} from '@dnd-kit/core';
import { usePage } from '@inertiajs/react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import BlockRenderer from '@/components/BlockRenderer';
import BlockList from '@/components/editor/BlockList';
import { blankBlock, blankPluginBlock, blockTypes, templateBlockTypes } from '@/components/editor/blocks';
import { type DragItem, type DropData, type EditorApi, EditorContext, type Target } from '@/components/editor/context';
import DragChip from '@/components/editor/DragChip';
import Inspector from '@/components/editor/Inspector';
import PaletteItem from '@/components/editor/PaletteItem';
import { type Pointer, dropTarget, innermost, insertionPoint, lengthOf } from '@/components/editor/placement';
import Segmented from '@/components/editor/Segmented';
import SelectionToolbar from '@/components/editor/SelectionToolbar';
import {
    ROOT,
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
import type { Block, Media, PageLayout, PluginBlockType, SharedProps } from '@/types';

type Device = 'desktop' | 'tablet' | 'mobile';
type Mode = 'edit' | 'preview';

const deviceWidths: Record<Device, string> = {
    desktop: '100%',
    tablet: '768px',
    mobile: '390px',
};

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
