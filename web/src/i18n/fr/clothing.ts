import { section } from '../translation';
import { clothingBase } from './clothing-base';
import { clothingEditor } from './clothing-editor';
import { clothingFlow } from './clothing-flow';
import { clothingTools } from './clothing-tools';

export const clothing = section('clothing', {
    ...clothingBase,
    ...clothingFlow,
    ...clothingEditor,
    ...clothingTools,
    position: (position) => String(position).padStart(3, '0'),
});
