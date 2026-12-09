import { useState } from 'react';
import { type NewBlock, useEditor } from '@/components/editor/context';
import { ROOT } from '@/components/editor/tree';
import { useBlockNames } from '@/components/editor/useBlockNames';
import { useI18n } from '@/i18n';
import { cn } from '@/lib/utils';

export default function Appender({ container, index }: { container: string; index: number }) {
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
