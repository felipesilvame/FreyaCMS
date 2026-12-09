import type { ReactNode } from 'react';
import { useEditor } from '@/components/editor/context';
import { useBlockNames } from '@/components/editor/useBlockNames';
import { useI18n } from '@/i18n';
import { cn } from '@/lib/utils';
import type { Block } from '@/types';

export default function SelectionToolbar({ block }: { block: Block }) {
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
