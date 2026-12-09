import { columnLayoutOf } from '@/components/BlockRenderer';
import { withColumnLayout } from '@/components/editor/tree';
import { useI18n } from '@/i18n';
import { cn } from '@/lib/utils';
import type { ColumnLayout, ColumnsBlock } from '@/types';

/** Every layout on offer, grouped by column count. Null is a single column. */
const groups: (ColumnLayout | null)[][] = [[null], ['1-1', '1-2', '2-1'], ['1-1-1', '1-2-1', '2-1-1', '1-1-2']];

export default function ColumnLayoutPicker({
    block,
    onChange,
    className,
}: {
    block: ColumnsBlock;
    onChange: (block: ColumnsBlock) => void;
    className?: string;
}) {
    const { t } = useI18n();
    const current = columnLayoutOf(block);

    return (
        <div role="group" aria-label={t('editor.column_layout')} className={cn('flex flex-wrap gap-1.5', className)}>
            {groups.map((layouts, group) => (
                <div key={group} className="flex gap-1 rounded-md border border-slate-200 bg-white p-0.5">
                    {layouts.map((layout) => {
                        const label = t(`editor.column_layouts.${layout ?? '1'}`);
                        const ratios = layout ? layout.split('-').map(Number) : [1];

                        return (
                            <button
                                key={layout ?? '1'}
                                type="button"
                                aria-label={label}
                                aria-pressed={current === layout}
                                title={label}
                                onClick={() => onChange(withColumnLayout(block, layout))}
                                className={cn(
                                    'flex h-6 w-10 gap-0.5 rounded p-1',
                                    current === layout
                                        ? 'bg-slate-900 text-white'
                                        : 'text-slate-400 hover:bg-slate-100 hover:text-slate-700',
                                )}
                            >
                                {ratios.map((ratio, index) => (
                                    <span key={index} className="rounded-sm bg-current" style={{ flexGrow: ratio }} />
                                ))}
                            </button>
                        );
                    })}
                </div>
            ))}
        </div>
    );
}
