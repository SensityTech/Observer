import { describe, expect, it } from 'vitest';

import { Permission } from '../api/generated/Permission';
import { readyPermissions, readyRoles } from './readyRoles';

const CRITICAL =
    Permission.ConsoleWrite |
    Permission.ArtifactsManage |
    Permission.UsersManage |
    Permission.SettingsManage |
    Permission.FilesManage |
    Permission.ChangesContent |
    Permission.BackupsDownload |
    Permission.BackupsRestore;

describe('Ready-made roles', () => {
    it('should hold nothing the panel marks critical, which is ticked by hand', () => {
        expect(readyRoles.filter((role) => (readyPermissions(role, []) & CRITICAL) !== 0n)).toEqual([]);
    });
});
