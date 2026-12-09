import { blockIcons, pluginTypeOf } from '@/components/editor/blocks';
import { type NewBlock, useEditor } from '@/components/editor/context';
import { useI18n } from '@/i18n';
import type { Block } from '@/types';

/** The icon, name and description the inserter shows for a block type. */
export function useBlockNames() {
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
