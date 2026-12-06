import { afterEach, describe, expect, it } from 'vitest';

import { forgetDiscordReturn, readDiscordReturn } from './discord';

const at = (address: string) => window.history.replaceState(null, '', address);

describe("Discord's way back", () => {
    afterEach(() => at('/'));

    it('should read a grant, then take it out of the address', () => {
        at('/login?next=1#discord=abcd');

        expect(readDiscordReturn()).toEqual({ grant: 'abcd' });
        forgetDiscordReturn();

        expect(window.location.hash).toBe('');
        expect(window.location.pathname + window.location.search).toBe('/login?next=1');
        expect(readDiscordReturn()).toBeNull();
    });

    it("should read a failure with Discord's reason", () => {
        at('/settings#discord-error=discord_unavailable&reason=botToken');

        expect(readDiscordReturn()).toEqual({ code: 'discord_unavailable', params: { reason: 'botToken' } });
    });

    it('should leave any other fragment alone', () => {
        at('/settings/users#roles');

        expect(readDiscordReturn()).toBeNull();
        forgetDiscordReturn();
        expect(window.location.hash).toBe('#roles');
    });
});
