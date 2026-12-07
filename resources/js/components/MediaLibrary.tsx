import { useCallback, useEffect, useRef, useState } from 'react';
import type { DragEvent } from 'react';
import { Button, Field, Input, Modal, Select, inputClass } from '@/components/ui';
import { RequestError, fetchMedia, postJson, uploadMedia } from '@/lib/http';
import { cn, formatBytes, mediaUrl } from '@/lib/utils';
import type { Media, MediaKind } from '@/types';

const kindIcons: Record<MediaKind, string> = {
    image: '🖼️',
    audio: '🎧',
    video: '🎬',
    document: '📄',
};

export function MediaThumb({ media, className }: { media: Media; className?: string }) {
    if (media.kind === 'image') {
        return (
            <img
                src={mediaUrl(media)}
                alt={media.alt ?? ''}
                className={cn('h-full w-full object-cover', className)}
                loading="lazy"
            />
        );
    }

    return (
        <div
            className={cn(
                'flex h-full w-full flex-col items-center justify-center gap-1 bg-slate-100 text-slate-500',
                className,
            )}
        >
            <span className="text-3xl" aria-hidden="true">
                {kindIcons[media.kind]}
            </span>
            <span className="px-2 text-center text-xs break-all">{media.file_name}</span>
        </div>
    );
}

interface UploadState {
    name: string;
    status: 'uploading' | 'done' | 'error';
    message?: string;
}

/** A drag-and-drop zone that uploads every dropped file and reports each new Media record. */
export function Uploader({
    onUploaded,
    accept,
    compact,
}: {
    onUploaded: (media: Media) => void;
    accept?: string;
    compact?: boolean;
}) {
    const [dragging, setDragging] = useState(false);
    const [uploads, setUploads] = useState<UploadState[]>([]);
    const input = useRef<HTMLInputElement>(null);

    const upload = useCallback(
        async (files: FileList | File[]) => {
            const list = Array.from(files);

            if (list.length === 0) {
                return;
            }

            setUploads(list.map((file) => ({ name: file.name, status: 'uploading' })));

            await Promise.all(
                list.map(async (file, index) => {
                    try {
                        const media = await uploadMedia(file);
                        setUploads((state) =>
                            state.map((item, i) => (i === index ? { ...item, status: 'done' } : item)),
                        );
                        onUploaded(media);
                    } catch (error) {
                        const message =
                            error instanceof RequestError ? (error.errors.file ?? error.message) : 'Upload failed';
                        setUploads((state) =>
                            state.map((item, i) => (i === index ? { ...item, status: 'error', message } : item)),
                        );
                    }
                }),
            );

            window.setTimeout(() => setUploads((state) => state.filter((item) => item.status === 'error')), 2500);
        },
        [onUploaded],
    );

    const onDrop = (event: DragEvent<HTMLDivElement>) => {
        event.preventDefault();
        setDragging(false);
        void upload(event.dataTransfer.files);
    };

    return (
        <div>
            <div
                onDragOver={(event) => {
                    event.preventDefault();
                    setDragging(true);
                }}
                onDragLeave={() => setDragging(false)}
                onDrop={onDrop}
                className={cn(
                    'flex flex-col items-center justify-center gap-2 rounded-lg border-2 border-dashed text-center transition',
                    compact ? 'px-4 py-5' : 'px-6 py-10',
                    dragging ? 'border-slate-900 bg-slate-100' : 'border-slate-300 bg-white',
                )}
            >
                <p className="text-sm text-slate-700">
                    Drag and drop files here, or{' '}
                    <button
                        type="button"
                        className="font-medium text-slate-900 underline"
                        onClick={() => input.current?.click()}
                    >
                        browse
                    </button>
                </p>
                <p className="text-xs text-slate-500">Images, audio, video and documents up to 20 MB each.</p>
                <input
                    ref={input}
                    type="file"
                    multiple
                    accept={accept}
                    className="hidden"
                    onChange={(event) => {
                        if (event.target.files) {
                            void upload(event.target.files);
                            event.target.value = '';
                        }
                    }}
                />
            </div>
            {uploads.length > 0 && (
                <ul className="mt-3 flex flex-col gap-1 text-xs">
                    {uploads.map((item, index) => (
                        <li
                            key={`${item.name}-${index}`}
                            className={cn(
                                'flex justify-between gap-3',
                                item.status === 'error' ? 'text-red-600' : 'text-slate-600',
                            )}
                        >
                            <span className="truncate">{item.name}</span>
                            <span>
                                {item.status === 'uploading'
                                    ? 'Uploading…'
                                    : item.status === 'done'
                                      ? 'Done'
                                      : item.message}
                            </span>
                        </li>
                    ))}
                </ul>
            )}
        </div>
    );
}

export function MediaGrid({
    items,
    selectedId,
    onSelect,
}: {
    items: Media[];
    selectedId?: number | null;
    onSelect: (media: Media) => void;
}) {
    return (
        <ul className="grid grid-cols-2 gap-3 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5">
            {items.map((media) => (
                <li key={media.id}>
                    <button
                        type="button"
                        onClick={() => onSelect(media)}
                        className={cn(
                            'block w-full overflow-hidden rounded-lg border bg-white text-left shadow-sm transition hover:shadow',
                            selectedId === media.id ? 'border-slate-900 ring-2 ring-slate-900/20' : 'border-slate-200',
                        )}
                    >
                        <div className="aspect-square">
                            <MediaThumb media={media} />
                        </div>
                        <div className="px-2 py-1.5">
                            <p className="truncate text-xs font-medium text-slate-800">
                                {media.title ?? media.file_name}
                            </p>
                            <p className="text-[11px] text-slate-500">
                                {media.kind} · {formatBytes(media.size)}
                            </p>
                        </div>
                    </button>
                </li>
            ))}
        </ul>
    );
}

/** Choose a file from the library (or upload a new one) and hand it back to the caller. */
export function MediaPicker({
    kind,
    onPick,
    onClose,
}: {
    kind?: MediaKind;
    onPick: (media: Media) => void;
    onClose: () => void;
}) {
    const [items, setItems] = useState<Media[]>([]);
    const [page, setPage] = useState(1);
    const [lastPage, setLastPage] = useState(1);
    const [query, setQuery] = useState('');
    const [loading, setLoading] = useState(true);
    const [error, setError] = useState<string | null>(null);

    useEffect(() => {
        let cancelled = false;
        setLoading(true);

        fetchMedia({ kind, q: query, page })
            .then((result) => {
                if (cancelled) return;
                setItems((current) => (page === 1 ? result.data : [...current, ...result.data]));
                setLastPage(result.last_page);
                setError(null);
            })
            .catch((reason: unknown) => {
                if (!cancelled) setError(reason instanceof Error ? reason.message : 'Could not load the library.');
            })
            .finally(() => {
                if (!cancelled) setLoading(false);
            });

        return () => {
            cancelled = true;
        };
    }, [kind, query, page]);

    return (
        <Modal title="Media library" onClose={onClose} wide>
            <div className="flex flex-col gap-4">
                <Uploader
                    compact
                    accept={kind === 'image' ? 'image/*' : undefined}
                    onUploaded={(media) => setItems((current) => [media, ...current])}
                />
                <Input
                    type="search"
                    placeholder="Search files…"
                    value={query}
                    onChange={(event) => {
                        setPage(1);
                        setQuery(event.target.value);
                    }}
                />
                {error && <p className="text-sm text-red-600">{error}</p>}
                {items.length === 0 && !loading ? (
                    <p className="py-8 text-center text-sm text-slate-500">No files yet.</p>
                ) : (
                    <MediaGrid items={items} onSelect={onPick} />
                )}
                {page < lastPage && (
                    <Button variant="secondary" onClick={() => setPage((value) => value + 1)} disabled={loading}>
                        {loading ? 'Loading…' : 'Load more'}
                    </Button>
                )}
            </div>
        </Modal>
    );
}

interface EditState {
    rotate: 0 | 90 | 180 | 270;
    flip_horizontal: boolean;
    flip_vertical: boolean;
    crop: { x: number; y: number; width: number; height: number } | null;
    scale: { width: number; height: number } | null;
}

/** Rotate, flip, crop and scale an image. Every edit produces a fresh file so cached URLs never go stale. */
export function ImageEditor({ media, onSaved }: { media: Media; onSaved: (media: Media) => void }) {
    const [edit, setEdit] = useState<EditState>({
        rotate: 0,
        flip_horizontal: false,
        flip_vertical: false,
        crop: null,
        scale: null,
    });
    const [saving, setSaving] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const [lockRatio, setLockRatio] = useState(true);

    const width = media.width ?? 0;
    const height = media.height ?? 0;
    const ratio = width && height ? width / height : 1;

    const rotateBy = (degrees: 90 | 270) =>
        setEdit((state) => ({ ...state, rotate: ((state.rotate + degrees) % 360) as EditState['rotate'] }));

    const setCrop = (patch: Partial<NonNullable<EditState['crop']>>) =>
        setEdit((state) => ({ ...state, crop: { ...(state.crop ?? { x: 0, y: 0, width, height }), ...patch } }));

    const setScale = (dimension: 'width' | 'height', value: number) =>
        setEdit((state) => {
            const current = state.scale ?? { width, height };
            const next = { ...current, [dimension]: value };

            if (lockRatio && value > 0) {
                if (dimension === 'width') next.height = Math.max(1, Math.round(value / ratio));
                else next.width = Math.max(1, Math.round(value * ratio));
            }

            return { ...state, scale: next };
        });

    const dirty =
        edit.rotate !== 0 || edit.flip_horizontal || edit.flip_vertical || edit.crop !== null || edit.scale !== null;

    const save = async () => {
        setSaving(true);
        setError(null);

        try {
            const updated = await postJson<Media>(`/admin/media/${media.id}/edits`, edit);
            setEdit({ rotate: 0, flip_horizontal: false, flip_vertical: false, crop: null, scale: null });
            onSaved(updated);
        } catch (reason) {
            setError(
                reason instanceof RequestError
                    ? (Object.values(reason.errors)[0] ?? reason.message)
                    : 'The edit failed.',
            );
        } finally {
            setSaving(false);
        }
    };

    const crop = edit.crop;
    const preview = {
        transform: `rotate(${edit.rotate}deg) scaleX(${edit.flip_horizontal ? -1 : 1}) scaleY(${edit.flip_vertical ? -1 : 1})`,
    };

    return (
        <div className="flex flex-col gap-4">
            <div className="relative mx-auto max-h-72 overflow-hidden rounded-md bg-slate-100">
                <img
                    src={mediaUrl(media)}
                    alt={media.alt ?? ''}
                    className="max-h-72 object-contain transition-transform"
                    style={preview}
                />
                {crop && width > 0 && height > 0 && edit.rotate === 0 && (
                    <div
                        aria-hidden="true"
                        className="pointer-events-none absolute border-2 border-white shadow-[0_0_0_9999px_rgba(15,23,42,0.55)]"
                        style={{
                            left: `${(crop.x / width) * 100}%`,
                            top: `${(crop.y / height) * 100}%`,
                            width: `${(crop.width / width) * 100}%`,
                            height: `${(crop.height / height) * 100}%`,
                        }}
                    />
                )}
            </div>

            <div className="flex flex-wrap gap-2">
                <Button variant="secondary" onClick={() => rotateBy(270)}>
                    ⟲ Rotate left
                </Button>
                <Button variant="secondary" onClick={() => rotateBy(90)}>
                    ⟳ Rotate right
                </Button>
                <Button
                    variant={edit.flip_horizontal ? 'primary' : 'secondary'}
                    onClick={() => setEdit((s) => ({ ...s, flip_horizontal: !s.flip_horizontal }))}
                >
                    ⇋ Flip horizontal
                </Button>
                <Button
                    variant={edit.flip_vertical ? 'primary' : 'secondary'}
                    onClick={() => setEdit((s) => ({ ...s, flip_vertical: !s.flip_vertical }))}
                >
                    ⇅ Flip vertical
                </Button>
            </div>

            <fieldset className="rounded-md border border-slate-200 p-3">
                <legend className="px-1 text-xs font-semibold text-slate-600 uppercase">Crop</legend>
                {crop ? (
                    <div className="grid grid-cols-4 gap-2">
                        {(['x', 'y', 'width', 'height'] as const).map((key) => (
                            <Field key={key} label={key.toUpperCase()}>
                                <Input
                                    type="number"
                                    min={0}
                                    value={crop[key]}
                                    onChange={(event) => setCrop({ [key]: Number(event.target.value) })}
                                />
                            </Field>
                        ))}
                        <Button
                            variant="ghost"
                            className="col-span-4 justify-start"
                            onClick={() => setEdit((s) => ({ ...s, crop: null }))}
                        >
                            Remove crop
                        </Button>
                    </div>
                ) : (
                    <Button variant="secondary" onClick={() => setCrop({})}>
                        Crop ({width}×{height})
                    </Button>
                )}
            </fieldset>

            <fieldset className="rounded-md border border-slate-200 p-3">
                <legend className="px-1 text-xs font-semibold text-slate-600 uppercase">Scale</legend>
                {edit.scale ? (
                    <div className="flex flex-wrap items-end gap-2">
                        <Field label="Width">
                            <Input
                                type="number"
                                min={1}
                                value={edit.scale.width}
                                onChange={(event) => setScale('width', Number(event.target.value))}
                            />
                        </Field>
                        <Field label="Height">
                            <Input
                                type="number"
                                min={1}
                                value={edit.scale.height}
                                onChange={(event) => setScale('height', Number(event.target.value))}
                            />
                        </Field>
                        <label className="flex items-center gap-2 pb-2 text-sm">
                            <input
                                type="checkbox"
                                checked={lockRatio}
                                onChange={(event) => setLockRatio(event.target.checked)}
                            />{' '}
                            Keep ratio
                        </label>
                        <Button variant="ghost" onClick={() => setEdit((s) => ({ ...s, scale: null }))}>
                            Reset
                        </Button>
                    </div>
                ) : (
                    <Button variant="secondary" onClick={() => setScale('width', width)}>
                        Scale ({width}×{height})
                    </Button>
                )}
            </fieldset>

            {error && <p className="text-sm text-red-600">{error}</p>}

            <div className="flex justify-end">
                <Button onClick={() => void save()} disabled={!dirty || saving}>
                    {saving ? 'Applying…' : 'Apply edits'}
                </Button>
            </div>
        </div>
    );
}

export function KindSelect({ value, onChange }: { value: string; onChange: (value: string) => void }) {
    return (
        <Select value={value} onChange={(event) => onChange(event.target.value)} className={cn(inputClass, 'w-auto')}>
            <option value="">All types</option>
            <option value="image">Images</option>
            <option value="audio">Audio</option>
            <option value="video">Video</option>
            <option value="document">Documents</option>
        </Select>
    );
}
