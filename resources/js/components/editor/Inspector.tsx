import { BlockSettings } from '@/components/editor/blocks';
import { useEditor } from '@/components/editor/context';
import { ROOT, columnsOwning, locate } from '@/components/editor/tree';
import { useBlockNames } from '@/components/editor/useBlockNames';
import { Button } from '@/components/ui';
import { useI18n } from '@/i18n';
import type { Block } from '@/types';

export default function Inspector({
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
