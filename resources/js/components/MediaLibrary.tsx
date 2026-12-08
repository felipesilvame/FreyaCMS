import { useCallback, useEffect, useRef, useState } from 'react';
import type { DragEvent } from 'react';
import { Button, Input, Modal, Select, inputClass } from '@/components/ui';
import { useI18n } from '@/i18n';
import { RequestError, fetchMedia, uploadMedia } from '@/lib/http';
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
    const { t, rich } = useI18n();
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
                            (error instanceof RequestError && (error.errors.file ?? error.message)) ||
                            t('media.upload_failed');
                        setUploads((state) =>
                            state.map((item, i) => (i === index ? { ...item, status: 'error', message } : item)),
                        );
                    }
                }),
            );

            window.setTimeout(() => setUploads((state) => state.filter((item) => item.status === 'error')), 2500);
        },
        [onUploaded, t],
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
                    {rich('media.drop', {
                        browse: (chunk) => (
                            <button
                                type="button"
                                className="font-medium text-slate-900 underline"
                                onClick={() => input.current?.click()}
                            >
                                {chunk}
                            </button>
                        ),
                    })}
                </p>
                <p className="text-xs text-slate-500">{t('media.limits')}</p>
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
                                    ? t('media.uploading')
                                    : item.status === 'done'
                                      ? t('media.done')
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
    const { t } = useI18n();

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
                                {t(`media.kinds.${media.kind}`)} · {formatBytes(media.size)}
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
    const { t } = useI18n();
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
                if (!cancelled) setError(reason instanceof RequestError ? reason.message : '');
            })
            .finally(() => {
                if (!cancelled) setLoading(false);
            });

        return () => {
            cancelled = true;
        };
    }, [kind, query, page]);

    return (
        <Modal title={t('media.title')} onClose={onClose} wide>
            <div className="flex flex-col gap-4">
                <Uploader
                    compact
                    accept={kind === 'image' ? 'image/*' : undefined}
                    onUploaded={(media) => setItems((current) => [media, ...current])}
                />
                <Input
                    type="search"
                    placeholder={t('media.search')}
                    value={query}
                    onChange={(event) => {
                        setPage(1);
                        setQuery(event.target.value);
                    }}
                />
                {error !== null && <p className="text-sm text-red-600">{error || t('media.load_failed')}</p>}
                {items.length === 0 && !loading ? (
                    <p className="py-8 text-center text-sm text-slate-500">{t('media.none_yet')}</p>
                ) : (
                    <MediaGrid items={items} onSelect={onPick} />
                )}
                {page < lastPage && (
                    <Button variant="secondary" onClick={() => setPage((value) => value + 1)} disabled={loading}>
                        {loading ? t('media.loading') : t('media.load_more')}
                    </Button>
                )}
            </div>
        </Modal>
    );
}

export function KindSelect({ value, onChange }: { value: string; onChange: (value: string) => void }) {
    const { t } = useI18n();

    return (
        <Select value={value} onChange={(event) => onChange(event.target.value)} className={cn(inputClass, 'w-auto')}>
            <option value="">{t('media.filter.all')}</option>
            <option value="image">{t('media.filter.image')}</option>
            <option value="audio">{t('media.filter.audio')}</option>
            <option value="video">{t('media.filter.video')}</option>
            <option value="document">{t('media.filter.document')}</option>
        </Select>
    );
}
