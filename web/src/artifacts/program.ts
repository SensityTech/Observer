import type { Edition } from '../api/generated/Edition';
import type { OneSync } from '../api/generated/OneSync';
import type { ServerProgram } from '../api/generated/ServerProgram';

export const EDITIONS: Edition[] = ['fivemLegacy', 'fivemEnhanced', 'redm'];

export const programOf = (edition: Edition): ServerProgram =>
    edition === 'fivemEnhanced' ? 'cfxServer' : 'fxServer';

/** The OneSync modes the edition's server program runs, as `Edition::onesync_modes` says. */
export const onesyncModes = (edition: Edition): OneSync[] =>
    edition === 'fivemEnhanced' ? ['on'] : ['off', 'on', 'legacy'];

/** A text that names FXServer, said of the program the server runs. */
export const forProgram = (text: string, program: ServerProgram | null | undefined) =>
    program === 'cfxServer' ? text.replaceAll('FXServer', 'cfx-server') : text;
