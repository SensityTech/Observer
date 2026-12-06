import { CircleAlert, LoaderCircle, OctagonAlert } from 'lucide-react';

import type { ClothingState } from '../api/generated/clothing/ClothingState';
import { Chip } from '../components/Chip';
import { useI18n } from '../i18n/I18nProvider';

/** Where a resource stands, as a chip: never the colour alone, a word with it. */
export function StateChip({ state }: { state: ClothingState }) {
    const { t, format } = useI18n();
    const words = t.clothing.states;
    switch (state.state) {
        case 'new':
            return <Chip>{words.new}</Chip>;
        case 'building':
            return (
                <Chip icon={LoaderCircle}>
                    {words.building(state.total === 0 ? 0 : Math.round((state.done / state.total) * 100))}
                </Chip>
            );
        case 'ready':
            return <Chip tone="accent">{words.ready}</Chip>;
        case 'heldByErrors':
            return (
                <Chip tone="warning" icon={CircleAlert}>
                    {words.held(state.errors)}
                </Chip>
            );
        case 'failed':
            return (
                <Chip tone="danger" icon={OctagonAlert}>
                    {words.failed}
                </Chip>
            );
        case 'deployed':
            return <Chip tone="success">{words.deployed}</Chip>;
        case 'inError':
            return (
                <Chip tone="warning" icon={CircleAlert}>
                    {words.inError(format.timestamp(state.since, { seconds: false }))}
                </Chip>
            );
        case 'rollingBack':
            return <Chip>{words.rollingBack}</Chip>;
    }
}
