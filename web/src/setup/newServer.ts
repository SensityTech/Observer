import { ApiError } from '../api/client';

/** Where FXServer's own message sends an owner for a key. */
export const LICENCE_PORTAL = 'https://portal.cfx.re/servers/registration-keys';

/** The form of a new server as typed: each field read, or null when it cannot be sent as it is. */
export type NewServerInput = {
    path: string | null;
    port: number | null;
    players: number | null;
    key: string | null;
};

const whole = (text: string, min: number, max: number) => {
    const trimmed = text.trim();
    if (!/^\d{1,5}$/.test(trimmed)) {
        return null;
    }
    const value = Number(trimmed);
    return value >= min && value <= max ? value : null;
};

const filled = (text: string) => (text.trim() === '' ? null : text.trim());

/** The fields of the form read as the API takes them. The key's shape is the API's to judge. */
export const newServerInput = (typed: {
    path: string;
    port: string;
    players: string;
    key: string;
}): NewServerInput => ({
    path: filled(typed.path),
    port: whole(typed.port, 1, 65_535),
    players: whole(typed.players, 1, 2048),
    key: filled(typed.key),
});

/** What a `new_server_refused` names under `param`, when it is one of `known`. */
export const refusedFor = <Known extends string>(
    error: unknown,
    param: 'folder' | 'port',
    known: Record<Known, string>,
): Known | null => {
    if (!(error instanceof ApiError) || error.code !== 'new_server_refused') {
        return null;
    }
    const value = error.params[param];
    return typeof value === 'string' && Object.hasOwn(known, value) ? (value as Known) : null;
};
