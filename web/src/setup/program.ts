import { createContext, use } from 'react';

import type { ServerProgram } from '../api/generated/ServerProgram';
import { forProgram } from '../artifacts/program';
import { useI18n } from '../i18n/I18nProvider';
import type { SetupStep } from './state';

/** The program of the edition the setup is for, which the steps name. */
export const SetupProgram = createContext<ServerProgram>('fxServer');

export const useStepName = () => {
    const { t } = useI18n();
    const program = use(SetupProgram);
    return (step: SetupStep) => forProgram(t.serverSetup.stepNames[step], program);
};
