import { useRef, useState } from 'react';
import type { KeyboardEvent, PointerEvent, ReactNode } from 'react';
import { Button, Field, Input } from '@/components/ui';
import { useI18n } from '@/i18n';
import { RequestError, postJson } from '@/lib/http';
import { cn, mediaUrl } from '@/lib/utils';
import type { Media } from '@/types';

interface Size {
    width: number;
    height: number;
}

interface Rect extends Size {
    x: number;
    y: number;
}

type Handle = 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w' | 'nw';

/** `free`, `original`, or a `width:height` pair such as `16:9`. */
type Aspect = string;

interface EditState {
    rotate: 0 | 90 | 180 | 270;
    flip_horizontal: boolean;
    flip_vertical: boolean;
    /** In the rotated and flipped image's pixels; `null` keeps the whole image. */
    crop: Rect | null;
    aspect: Aspect;
    /** `lead` is the side the user typed; the other follows it while the ratio is locked. */
    scale: (Size & { lead: 'width' | 'height' }) | null;
}

const pristine: EditState = {
    rotate: 0,
    flip_horizontal: false,
    flip_vertical: false,
    crop: null,
    aspect: 'free',
    scale: null,
};

const aspects: Aspect[] = ['free', 'original', '1:1', '4:3', '3:2', '16:9', '5:4', '3:4', '2:3', '9:16', '4:5'];

const scalePresets = [25, 50, 75];

const maxDimension = 8000;

const handles: Record<Handle, string> = {
    nw: 'left-0 top-0 cursor-nwse-resize',
    n: 'left-1/2 top-0 cursor-ns-resize',
    ne: 'left-full top-0 cursor-nesw-resize',
    e: 'left-full top-1/2 cursor-ew-resize',
    se: 'left-full top-full cursor-nwse-resize',
    s: 'left-1/2 top-full cursor-ns-resize',
    sw: 'left-0 top-full cursor-nesw-resize',
    w: 'left-0 top-1/2 cursor-ew-resize',
};

const clamp = (value: number, min: number, max: number) => Math.min(Math.max(value, min), max);

function aspectRatio(aspect: Aspect, bounds: Size): number | null {
    if (aspect === 'free') return null;
    if (aspect === 'original') return bounds.width / bounds.height;

    const [width, height] = aspect.split(':').map(Number);

    return width / height;
}

const turnAspect = (aspect: Aspect): Aspect => (aspect.includes(':') ? aspect.split(':').reverse().join(':') : aspect);

/** Snap to whole pixels by rounding the edges, so the side opposite a dragged handle stays put. */
function snap(rect: Rect, bounds: Size): Rect {
    const x = clamp(Math.round(rect.x), 0, bounds.width - 1);
    const y = clamp(Math.round(rect.y), 0, bounds.height - 1);
    const right = clamp(Math.round(rect.x + rect.width), x + 1, bounds.width);
    const bottom = clamp(Math.round(rect.y + rect.height), y + 1, bounds.height);

    return { x, y, width: right - x, height: bottom - y };
}

function moveCrop(start: Rect, dx: number, dy: number, bounds: Size): Rect {
    return {
        ...start,
        x: Math.round(clamp(start.x + dx, 0, bounds.width - start.width)),
        y: Math.round(clamp(start.y + dy, 0, bounds.height - start.height)),
    };
}

function resizeCrop(
    start: Rect,
    handle: Handle,
    dx: number,
    dy: number,
    bounds: Size,
    ratio: number | null,
    min: number,
): Rect {
    const west = handle.includes('w');
    const east = handle.includes('e');
    const north = handle.includes('n');
    const south = handle.includes('s');
    let left = start.x;
    let top = start.y;
    let right = start.x + start.width;
    let bottom = start.y + start.height;

    if (ratio === null) {
        if (west) left = clamp(left + dx, 0, right - min);
        if (east) right = clamp(right + dx, left + min, bounds.width);
        if (north) top = clamp(top + dy, 0, bottom - min);
        if (south) bottom = clamp(bottom + dy, top + min, bounds.height);

        return snap({ x: left, y: top, width: right - left, height: bottom - top }, bounds);
    }

    // With a locked ratio a corner pivots on the opposite corner; an edge pivots on the opposite
    // edge and grows evenly to both sides of the other axis.
    const centerX = start.x + start.width / 2;
    const centerY = start.y + start.height / 2;
    const wantedWidth = start.width + (west ? -dx : east ? dx : 0);
    const wantedHeight = start.height + (north ? -dy : south ? dy : 0);
    const roomX = west ? right : east ? bounds.width - left : 2 * Math.min(centerX, bounds.width - centerX);
    const roomY = north ? bottom : south ? bounds.height - top : 2 * Math.min(centerY, bounds.height - centerY);

    const wanted =
        (west || east) && (north || south)
            ? Math.max(wantedWidth, wantedHeight * ratio)
            : west || east
              ? wantedWidth
              : wantedHeight * ratio;
    const width = clamp(wanted, Math.max(min, min * ratio), Math.min(roomX, roomY * ratio));
    const height = width / ratio;

    return snap(
        {
            x: west ? right - width : east ? left : centerX - width / 2,
            y: north ? bottom - height : south ? top : centerY - height / 2,
            width,
            height,
        },
        bounds,
    );
}

/** Reshape the crop to a ratio, keeping its centre and longest side where the image allows. */
function fitAspect(crop: Rect, bounds: Size, ratio: number): Rect {
    const longest = Math.max(crop.width, crop.height);
    const width = Math.min(ratio >= 1 ? longest : longest * ratio, bounds.width, bounds.height * ratio);
    const height = width / ratio;

    return snap(
        {
            x: clamp(crop.x + crop.width / 2 - width / 2, 0, bounds.width - width),
            y: clamp(crop.y + crop.height / 2 - height / 2, 0, bounds.height - height),
            width,
            height,
        },
        bounds,
    );
}

/** Where the crop lands after the image under it turns a quarter; `bounds` is the size before turning. */
function turnCrop(crop: Rect, bounds: Size, degrees: 90 | 270): Rect {
    return degrees === 90
        ? { x: bounds.height - crop.y - crop.height, y: crop.x, width: crop.height, height: crop.width }
        : { x: crop.y, y: bounds.width - crop.x - crop.width, width: crop.height, height: crop.width };
}

function NumberField({
    label,
    value,
    min,
    max,
    onCommit,
}: {
    label: string;
    value: number;
    min: number;
    max: number;
    onCommit: (value: number) => void;
}) {
    // While focused the field shows what was typed, so clamping never fights the keyboard.
    const [draft, setDraft] = useState<string | null>(null);

    return (
        <Field label={label}>
            <Input
                type="number"
                inputMode="numeric"
                min={min}
                max={max}
                value={draft ?? value}
                className="tabular-nums"
                onChange={(event) => {
                    setDraft(event.target.value);

                    if (event.target.value !== '' && Number.isFinite(event.target.valueAsNumber)) {
                        onCommit(Math.round(event.target.valueAsNumber));
                    }
                }}
                onBlur={() => setDraft(null)}
            />
        </Field>
    );
}

function AspectIcon({ aspect, bounds }: { aspect: Aspect; bounds: Size }) {
    const ratio = aspectRatio(aspect, bounds) ?? 1;

    return (
        <span
            aria-hidden="true"
            className={cn('block rounded-[2px] border border-current', aspect === 'free' && 'border-dashed')}
            style={{ width: ratio >= 1 ? 14 : 14 * ratio, height: ratio >= 1 ? 14 / ratio : 14 }}
        />
    );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
    return (
        <section className="flex flex-col gap-2">
            <h3 className="text-xs font-semibold tracking-wide text-slate-500 uppercase">{title}</h3>
            {children}
        </section>
    );
}

/**
 * Rotate, flip, crop and scale an image, in that order, matching `actions::images::apply` on the server.
 * Every edit produces a fresh file so cached URLs never go stale.
 */
export function ImageEditor({
    media,
    onSaved,
    onCancel,
}: {
    media: Media;
    onSaved: (media: Media) => void;
    onCancel?: () => void;
}) {
    const { t } = useI18n();
    const [edit, setEdit] = useState<EditState>(pristine);
    const [lockRatio, setLockRatio] = useState(true);
    const [natural, setNatural] = useState<Size | null>(null);
    const [saving, setSaving] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const stage = useRef<HTMLDivElement>(null);
    const box = useRef<HTMLDivElement>(null);
    const drag = useRef<{ mode: Handle | 'move'; x: number; y: number; crop: Rect; perPixel: number } | null>(null);

    const source: Size = {
        width: media.width ?? natural?.width ?? 0,
        height: media.height ?? natural?.height ?? 0,
    };
    const boundsAt = (rotate: number): Size =>
        rotate % 180 === 0 ? source : { width: source.height, height: source.width };
    const bounds = boundsAt(edit.rotate);
    const measured = bounds.width > 0 && bounds.height > 0;
    const turned = edit.rotate % 180 !== 0;

    const crop: Rect = edit.crop ?? { x: 0, y: 0, ...bounds };
    const cropped = crop.width !== bounds.width || crop.height !== bounds.height;
    const ratio = aspectRatio(edit.aspect, bounds);

    const cropRatio = crop.width / crop.height;
    const output: Size = !edit.scale
        ? { width: crop.width, height: crop.height }
        : !lockRatio
          ? { width: edit.scale.width, height: edit.scale.height }
          : edit.scale.lead === 'width'
            ? { width: edit.scale.width, height: Math.max(1, Math.round(edit.scale.width / cropRatio)) }
            : { width: Math.max(1, Math.round(edit.scale.height * cropRatio)), height: edit.scale.height };
    const scaled = output.width !== crop.width || output.height !== crop.height;
    const outputValid = [output.width, output.height].every((side) => side >= 1 && side <= maxDimension);

    const dirty = edit.rotate !== 0 || edit.flip_horizontal || edit.flip_vertical || cropped || scaled;

    const setCrop = (next: Rect) => setEdit((state) => ({ ...state, crop: next }));

    // The server rotates before it flips, so a quarter turn after a flip swaps the flip's axis.
    const rotateBy = (degrees: 90 | 270) =>
        setEdit((state) => ({
            ...state,
            rotate: ((state.rotate + degrees) % 360) as EditState['rotate'],
            flip_horizontal: state.flip_vertical,
            flip_vertical: state.flip_horizontal,
            crop: state.crop && turnCrop(state.crop, boundsAt(state.rotate), degrees),
            aspect: turnAspect(state.aspect),
            scale: state.scale && {
                width: state.scale.height,
                height: state.scale.width,
                lead: state.scale.lead === 'width' ? 'height' : 'width',
            },
        }));

    const flip = (axis: 'horizontal' | 'vertical') =>
        setEdit((state) => {
            const size = boundsAt(state.rotate);

            return axis === 'horizontal'
                ? {
                      ...state,
                      flip_horizontal: !state.flip_horizontal,
                      crop: state.crop && { ...state.crop, x: size.width - state.crop.x - state.crop.width },
                  }
                : {
                      ...state,
                      flip_vertical: !state.flip_vertical,
                      crop: state.crop && { ...state.crop, y: size.height - state.crop.y - state.crop.height },
                  };
        });

    const chooseAspect = (aspect: Aspect) => {
        const next = aspectRatio(aspect, bounds);

        setEdit((state) => ({ ...state, aspect, crop: next === null ? state.crop : fitAspect(crop, bounds, next) }));
    };

    const setCropField = (key: keyof Rect, value: number) => {
        const next = { ...crop };

        if (key === 'x') next.x = clamp(value, 0, bounds.width - crop.width);
        if (key === 'y') next.y = clamp(value, 0, bounds.height - crop.height);

        if (key === 'width') {
            const room =
                ratio === null
                    ? bounds.width - crop.x
                    : Math.min(bounds.width - crop.x, (bounds.height - crop.y) * ratio);
            next.width = clamp(value, 1, Math.max(1, Math.floor(room)));
            if (ratio !== null) next.height = Math.max(1, Math.round(next.width / ratio));
        }

        if (key === 'height') {
            const room =
                ratio === null
                    ? bounds.height - crop.y
                    : Math.min(bounds.height - crop.y, (bounds.width - crop.x) / ratio);
            next.height = clamp(value, 1, Math.max(1, Math.floor(room)));
            if (ratio !== null) next.width = Math.max(1, Math.round(next.height * ratio));
        }

        setCrop(next);
    };

    const setScale = (lead: 'width' | 'height', value: number) =>
        setEdit((state) => ({ ...state, scale: { ...output, [lead]: value, lead } }));

    const startDrag = (mode: Handle | 'move') => (event: PointerEvent<HTMLElement>) => {
        if (event.button !== 0 || !stage.current) return;

        event.preventDefault();
        event.stopPropagation();
        event.currentTarget.setPointerCapture(event.pointerId);
        box.current?.focus({ preventScroll: true });
        drag.current = {
            mode,
            x: event.clientX,
            y: event.clientY,
            crop,
            perPixel: bounds.width / stage.current.getBoundingClientRect().width,
        };
    };

    const onDrag = (event: PointerEvent<HTMLElement>) => {
        const active = drag.current;
        if (!active) return;

        const dx = (event.clientX - active.x) * active.perPixel;
        const dy = (event.clientY - active.y) * active.perPixel;
        const min = Math.min(bounds.width, bounds.height, Math.max(1, Math.round(24 * active.perPixel)));

        setCrop(
            active.mode === 'move'
                ? moveCrop(active.crop, dx, dy, bounds)
                : resizeCrop(active.crop, active.mode, dx, dy, bounds, ratio, min),
        );
    };

    const endDrag = () => {
        if (!drag.current) return;
        drag.current = null;

        // A drag released over the modal backdrop would otherwise count as a click that closes it.
        const swallow = (event: MouseEvent) => event.stopPropagation();
        window.addEventListener('click', swallow, true);
        window.setTimeout(() => window.removeEventListener('click', swallow, true), 0);
    };

    const nudge = (event: KeyboardEvent<HTMLDivElement>) => {
        const step = event.shiftKey ? 10 : 1;
        const moves: Record<string, [number, number]> = {
            ArrowLeft: [-step, 0],
            ArrowRight: [step, 0],
            ArrowUp: [0, -step],
            ArrowDown: [0, step],
        };
        const move = moves[event.key];

        if (move) {
            event.preventDefault();
            setCrop(moveCrop(crop, move[0], move[1], bounds));
        }
    };

    const save = async () => {
        setSaving(true);
        setError(null);

        try {
            const updated = await postJson<Media>(`/admin/media/${media.id}/edits`, {
                rotate: edit.rotate,
                flip_horizontal: edit.flip_horizontal,
                flip_vertical: edit.flip_vertical,
                crop: cropped ? crop : null,
                scale: scaled ? output : null,
            });
            setEdit(pristine);
            onSaved(updated);
        } catch (reason) {
            setError(
                (reason instanceof RequestError && (Object.values(reason.errors)[0] ?? reason.message)) ||
                    t('media.editor.failed'),
            );
        } finally {
            setSaving(false);
        }
    };

    const percent = (value: number, total: number) => `${(value / total) * 100}%`;
    const cropFrame = measured
        ? {
              left: percent(crop.x, bounds.width),
              top: percent(crop.y, bounds.height),
              width: percent(crop.width, bounds.width),
              height: percent(crop.height, bounds.height),
          }
        : undefined;
    const cropLabels = { x: 'X', y: 'Y', width: t('common.width'), height: t('common.height') };
    const cropLimits = {
        x: [0, bounds.width - crop.width],
        y: [0, bounds.height - crop.height],
        width: [1, bounds.width - crop.x],
        height: [1, bounds.height - crop.y],
    };

    return (
        <div className="grid gap-5 md:grid-cols-[minmax(0,1fr)_19rem]">
            <div className="flex flex-col gap-2">
                <div className="flex items-center justify-center rounded-md bg-slate-100 p-4">
                    <div
                        ref={stage}
                        className="relative touch-none select-none"
                        style={
                            measured
                                ? {
                                      width: `min(100%, calc(55vh * ${bounds.width / bounds.height}))`,
                                      aspectRatio: `${bounds.width} / ${bounds.height}`,
                                  }
                                : undefined
                        }
                    >
                        <div className={cn(measured && 'absolute inset-0 overflow-hidden')}>
                            <img
                                src={mediaUrl(media)}
                                alt={media.alt ?? ''}
                                draggable={false}
                                onLoad={(event) =>
                                    setNatural({
                                        width: event.currentTarget.naturalWidth,
                                        height: event.currentTarget.naturalHeight,
                                    })
                                }
                                className={cn(measured ? 'absolute top-1/2 left-1/2 max-w-none' : 'max-h-[55vh]')}
                                style={
                                    measured
                                        ? {
                                              width: turned ? percent(bounds.height, bounds.width) : '100%',
                                              height: turned ? percent(bounds.width, bounds.height) : '100%',
                                              transform: `translate(-50%, -50%) scale(${edit.flip_horizontal ? -1 : 1}, ${edit.flip_vertical ? -1 : 1}) rotate(${edit.rotate}deg)`,
                                          }
                                        : undefined
                                }
                            />
                            {cropFrame && (
                                <div
                                    aria-hidden="true"
                                    className="pointer-events-none absolute shadow-[0_0_0_9999px_rgba(15,23,42,0.6)]"
                                    style={cropFrame}
                                />
                            )}
                        </div>

                        {cropFrame && (
                            <div
                                ref={box}
                                role="group"
                                tabIndex={0}
                                aria-label={t('media.editor.crop_area', { width: crop.width, height: crop.height })}
                                className="absolute cursor-move border border-white outline-1 outline-slate-900/50 focus-visible:outline-2 focus-visible:outline-sky-400"
                                style={cropFrame}
                                onPointerDown={startDrag('move')}
                                onPointerMove={onDrag}
                                onPointerUp={endDrag}
                                onPointerCancel={endDrag}
                                onKeyDown={nudge}
                            >
                                <div aria-hidden="true" className="pointer-events-none absolute inset-0">
                                    <span className="absolute inset-y-0 left-1/3 w-px bg-white/50" />
                                    <span className="absolute inset-y-0 left-2/3 w-px bg-white/50" />
                                    <span className="absolute inset-x-0 top-1/3 h-px bg-white/50" />
                                    <span className="absolute inset-x-0 top-2/3 h-px bg-white/50" />
                                </div>
                                {(Object.keys(handles) as Handle[]).map((handle) => (
                                    <span
                                        key={handle}
                                        aria-hidden="true"
                                        onPointerDown={startDrag(handle)}
                                        className={cn(
                                            'absolute flex size-7 -translate-x-1/2 -translate-y-1/2 items-center justify-center',
                                            handles[handle],
                                        )}
                                    >
                                        <span className="size-3 rounded-full border-2 border-slate-900 bg-white shadow" />
                                    </span>
                                ))}
                            </div>
                        )}
                    </div>
                </div>
                <p className="text-xs text-slate-500">{t('media.editor.crop_hint')}</p>
            </div>

            <div className="flex flex-col gap-5">
                <Section title={t('media.editor.transform')}>
                    <div className="grid grid-cols-4 gap-2">
                        {(
                            [
                                ['⟲', 'rotate_left', false, () => rotateBy(270)],
                                ['⟳', 'rotate_right', false, () => rotateBy(90)],
                                ['⇋', 'flip_horizontal', edit.flip_horizontal, () => flip('horizontal')],
                                ['⇅', 'flip_vertical', edit.flip_vertical, () => flip('vertical')],
                            ] as const
                        ).map(([icon, key, active, action]) => (
                            <Button
                                key={key}
                                variant={active ? 'primary' : 'secondary'}
                                className="text-base"
                                title={t(`media.editor.${key}`)}
                                aria-label={t(`media.editor.${key}`)}
                                aria-pressed={key.startsWith('flip') ? active : undefined}
                                onClick={action}
                            >
                                <span aria-hidden="true">{icon}</span>
                            </Button>
                        ))}
                    </div>
                </Section>

                <Section title={t('media.editor.crop')}>
                    <div className="flex flex-wrap gap-1.5" role="group" aria-label={t('media.editor.aspect')}>
                        {aspects.map((aspect) => (
                            <button
                                key={aspect}
                                type="button"
                                aria-pressed={edit.aspect === aspect}
                                onClick={() => chooseAspect(aspect)}
                                disabled={!measured}
                                className={cn(
                                    'inline-flex h-8 items-center gap-1.5 rounded-md border px-2 text-xs font-medium transition',
                                    edit.aspect === aspect
                                        ? 'border-slate-900 bg-slate-900 text-white'
                                        : 'border-slate-300 bg-white text-slate-700 hover:bg-slate-50',
                                )}
                            >
                                {measured && <AspectIcon aspect={aspect} bounds={bounds} />}
                                {aspect === 'free'
                                    ? t('media.editor.free')
                                    : aspect === 'original'
                                      ? t('media.editor.original')
                                      : aspect}
                            </button>
                        ))}
                    </div>
                    {measured && (
                        <div className="grid grid-cols-2 gap-2">
                            {(['width', 'height', 'x', 'y'] as const).map((key) => (
                                <NumberField
                                    key={key}
                                    label={cropLabels[key]}
                                    value={crop[key]}
                                    min={cropLimits[key][0]}
                                    max={cropLimits[key][1]}
                                    onCommit={(value) => setCropField(key, value)}
                                />
                            ))}
                        </div>
                    )}
                    {cropped && (
                        <Button
                            variant="ghost"
                            className="justify-start px-0 hover:bg-transparent"
                            onClick={() => setEdit((state) => ({ ...state, crop: null, aspect: 'free' }))}
                        >
                            {t('media.editor.remove_crop')}
                        </Button>
                    )}
                </Section>

                {measured && (
                    <Section title={t('media.editor.scale')}>
                        <div className="grid grid-cols-2 gap-2">
                            <NumberField
                                label={t('common.width')}
                                value={output.width}
                                min={1}
                                max={maxDimension}
                                onCommit={(value) => setScale('width', value)}
                            />
                            <NumberField
                                label={t('common.height')}
                                value={output.height}
                                min={1}
                                max={maxDimension}
                                onCommit={(value) => setScale('height', value)}
                            />
                        </div>
                        <div className="flex flex-wrap items-center gap-1.5">
                            {scalePresets.map((preset) => (
                                <button
                                    key={preset}
                                    type="button"
                                    onClick={() =>
                                        setEdit((state) => ({
                                            ...state,
                                            scale: {
                                                width: Math.max(1, Math.round((crop.width * preset) / 100)),
                                                height: Math.max(1, Math.round((crop.height * preset) / 100)),
                                                lead: 'width',
                                            },
                                        }))
                                    }
                                    className="h-8 rounded-md border border-slate-300 bg-white px-2 text-xs font-medium text-slate-700 transition hover:bg-slate-50"
                                >
                                    {preset}%
                                </button>
                            ))}
                            {scaled && (
                                <Button
                                    variant="ghost"
                                    className="h-8 px-2 text-xs"
                                    onClick={() => setEdit((state) => ({ ...state, scale: null }))}
                                >
                                    {t('media.editor.reset')}
                                </Button>
                            )}
                        </div>
                        <label className="flex items-center gap-2 text-sm text-slate-700">
                            <input
                                type="checkbox"
                                className="size-4 rounded border-slate-300"
                                checked={lockRatio}
                                onChange={(event) => setLockRatio(event.target.checked)}
                            />
                            {t('media.editor.keep_ratio')}
                        </label>
                        {!outputValid && <p className="text-xs text-red-600">{t('media.editor.bad_size')}</p>}
                    </Section>
                )}

                <div className="mt-auto flex flex-col gap-3 border-t border-slate-200 pt-4">
                    {measured && (
                        <p className="flex justify-between text-sm text-slate-600">
                            <span>{t('media.editor.result')}</span>
                            <span className="font-medium text-slate-900 tabular-nums">
                                {output.width} × {output.height} px
                            </span>
                        </p>
                    )}
                    {error && <p className="text-sm text-red-600">{error}</p>}
                    <div className="flex flex-wrap items-center justify-end gap-2">
                        {dirty && (
                            <Button variant="ghost" className="mr-auto" onClick={() => setEdit(pristine)}>
                                {t('media.editor.reset_all')}
                            </Button>
                        )}
                        {onCancel && (
                            <Button variant="secondary" onClick={onCancel}>
                                {t('common.cancel')}
                            </Button>
                        )}
                        <Button onClick={() => void save()} disabled={!dirty || !outputValid || saving}>
                            {saving ? t('media.editor.applying') : t('media.editor.apply')}
                        </Button>
                    </div>
                </div>
            </div>
        </div>
    );
}
