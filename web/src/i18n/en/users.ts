import type { ReauthWindow } from '../../api/generated/ReauthWindow';
import { addWords } from '../catalog';
import { count, list } from '../en';

export const users = {
    add: 'Add a user',
    caption: 'Accounts',
    user: 'User',
    permissions: 'Permissions',
    lastLogin: 'Last sign-in',
    created: 'Created',
    actions: 'Actions',
    owner: 'Owner',
    you: 'You',
    temporary: 'Temporary password',
    twoFactorChip: 'Two-factor',
    twoFactor: {
        title: 'Two-factor authentication',
        require: 'Require it for every account',
        about: 'An account without it can only set it up, from its own page, until it does. An account that signs in with Discord needs it on in Discord, which Observer checks each time it signs in with Discord.',
        ownerFirst: 'Turn it on for your own account first, in My account.',
        on: 'Every account now needs two-factor authentication.',
        off: 'Accounts no longer need two-factor authentication.',
        loadFailed: 'The requirement could not be loaded.',
    },
    allPermissions: 'Every permission',
    permissionCount: (value: number) =>
        value === 0 ? 'No permission' : count(value, { one: 'permission', other: 'permissions' }),
    never: 'Never',
    actionsFor: (username: string) => `Actions for ${username}`,
    edit: 'Edit permissions',
    reset: 'Reset the password',
    revoke: 'Sign out everywhere',
    delete: 'Delete',
    loadFailed: 'The accounts could not be loaded.',
    create: {
        title: 'Add a user',
        username: 'Username',
        usernameHint: '3 to 32 letters, digits, dots, dashes or underscores.',
        noRole: 'No role yet. Make one first with New role, which has ready-made ones, or tick the permissions below.',
        submit: 'Create the account',
    },
    temporaryPassword: {
        created: (username: string) => `${username} can sign in`,
        reset: (username: string) => `New temporary password for ${username}`,
        body: 'Give them this password. It is shown once, works for 72 hours, and must be changed at the first sign-in.',
        label: 'Temporary password',
        done: 'Done',
    },
    editDialog: {
        title: (username: string) => `Permissions of ${username}`,
        submit: 'Save the permissions',
        discordRoles: 'Roles from Discord',
        discordRolesHint: 'Changed on Discord only. Read again every 2 minutes.',
        noRole: 'None',
        rolesHere: 'Roles given here',
        discordAccount:
            'This account signs in with Discord and has no password here. It confirms who it is through Discord.',
        servers: 'Where its own permissions hold',
        serversHint:
            'Its roles hold where each role says. Managing accounts, the audit log and file access are Observer’s own: permissions limited to some servers cannot include them.',
    },
    serversChoice: {
        reach: { every: 'Every server', some: 'Some servers' },
        choose: 'Choose at least one server.',
        hubServers: 'This hub',
        node: (node: string) => `Node ${node}`,
        everyServerOf: (node: string) => `Every server of ${node}`,
        everyServerOfHint: 'Servers this node adds later included',
        onNode: (node: string, server: string) => `${server} on ${node}`,
    },
    onServers: (names: string) => `On ${names} only`,
    ownOnServers: (names: string) => `Own permissions on ${names} only`,
    resetDialog: {
        title: (username: string) => `Reset the password of ${username}?`,
        body: 'Their sessions end now, and they sign in again with a temporary password you give them.',
        submit: 'Reset the password',
    },
    revokeDialog: {
        title: (username: string) => `Sign ${username} out everywhere?`,
        body: 'Every session of this account ends now. They can sign in again with their password.',
        submit: 'Sign out everywhere',
    },
    deleteDialog: {
        title: (username: string) => `Delete ${username}?`,
        body: 'The account and its sessions are deleted. The audit log keeps what it did. This cannot be undone.',
        confirm: (username: string) => `Type ${username} to confirm`,
        submit: 'Delete the account',
    },
    discord: 'Discord',
    roles: {
        caption: 'Roles',
        about: 'A user holds their own permissions and those of their roles.',
        add: 'New role',
        role: 'Role',
        permissions: 'Permissions',
        fromDiscord: 'Given by Discord',
        heldBy: 'Held by',
        none: 'None',
        empty: 'No role yet. A role is a set of permissions you give several accounts at once, by hand or through Discord.',
        edit: 'Edit',
        editFor: (name: string) => `Edit ${name}`,
        copyFor: (name: string) => `Copy ${name}`,
        loadFailed: 'The roles could not be loaded.',
        unknownLink: (id: string) => `Discord role ${id}`,
        created: (name: string) => `The role ${name} was created.`,
        saved: (name: string) => `The role ${name} was saved.`,
        deleted: (name: string) => `The role ${name} was deleted.`,
        start: {
            label: 'Start from',
            blank: 'Nothing ticked',
            copyOf: (name: string) => `A copy of ${name}`,
            copyName: (name: string) => `${Array.from(name).slice(0, 27).join('')} copy`,
            ready: {
                support: {
                    name: 'Support',
                    about: 'Sees who is online, writes to a player and reads the logs.',
                },
                moderator: {
                    name: 'Moderator',
                    about: 'Support, and kicks and bans players, follows them on the map, and watches their view and the recordings of their deaths.',
                },
                administrator: {
                    name: 'Administrator',
                    about: 'Moderator, and runs the server day to day: restarts, resources, allowlist, every ban.',
                },
                developer: {
                    name: 'Developer',
                    about: 'Works on the resources: reads the console, the crashes and what changed, restarts a resource and manages the clothing. Sends no console command.',
                },
            },
        },
        dialog: {
            createTitle: 'New role',
            editTitle: (name: string) => `Edit ${name}`,
            name: 'Name',
            nameHint: '1 to 32 characters.',
            links: 'Discord roles that give it',
            linksHint:
                'Anyone holding one of these on Discord holds this role here, read again every 2 minutes. Only the owner links roles.',
            linksOff: 'Turn Discord sign-in on in its settings to give this role through Discord.',
            addLink: 'Add a role of your Discord server…',
            everyone: '@everyone (every member)',
            removeLink: (name: string) => `Remove ${name}`,
            nameTaken: 'Another role already has this name.',
            holders: (holders: number) =>
                `${count(holders, { one: 'account holds', other: 'accounts hold' })} this role. A change reaches them at their next click; nobody is signed out.`,
            servers: 'Where it holds',
            serversHint:
                'Managing accounts, the audit log and file access are Observer’s own: a role limited to some servers cannot give them.',
            create: 'Create the role',
            save: 'Save the role',
            delete: 'Delete the role',
        },
        deleteDialog: {
            title: (name: string) => `Delete ${name}?`,
            body: (holders: number) =>
                holders === 0
                    ? 'No account holds it. This cannot be undone.'
                    : holders === 1
                      ? 'One account holds it and loses what it gives now. This cannot be undone.'
                      : `${count(holders, { one: 'account', other: 'accounts' })} hold it and lose what it gives them now. This cannot be undone.`,
            submit: 'Delete the role',
        },
    },
    saved: (username: string) => `The permissions of ${username} were saved.`,
    revoked: (username: string) => `${username} was signed out everywhere.`,
    deleted: (username: string) => `${username} was deleted.`,
    editor: {
        legend: 'Permissions',
        implies: (names: string[]) => `Includes ${list(names)}.`,
        grantedWith: (names: string[]) => `Granted with ${list(names)}.`,
        notHeld: 'You do not hold this permission, so you cannot change it.',
        loadFailed: 'The permission catalog could not be loaded.',
    },
    reauthentication: {
        title: 'Sensitive actions',
        label: 'Ask for the password again',
        windows: {
            tenMinutes: 'After 10 minutes',
            oneHour: 'After 1 hour',
            eightHours: 'After 8 hours',
            signIn: 'Only at sign-in',
        } satisfies Record<ReauthWindow, string>,
        byDefault: (window: string) => `${window} (default)`,
        about: 'Sensitive actions ask for the password again, and for the two-factor code of an account that has one, once this long has passed since it was last entered. Signing in counts. This holds for every account.',
        removes: {
            oneHour:
                'For an hour after the password was last entered, anyone at a signed-in panel can change settings, builds, backups and restarts without it, and on your own session the launch settings and the server.cfg, which run code on the host.',
            eightHours:
                'For eight hours after the password was last entered, anyone at a signed-in panel can change settings, builds, backups and restarts without it, and on your own session the launch settings and the server.cfg, which run code on the host.',
            signIn: 'A signed-in panel no longer asks for it until its session ends, after 12 hours unused or 7 days. Anyone who reaches one, on a computer left unlocked or with a stolen session, can change settings, builds, backups and restarts without the password, and on your own session the launch settings and the server.cfg, which run code on the host.',
        },
        alwaysAsked:
            'Whatever you choose, these still ask for it after 10 minutes: accounts and roles, Discord sign-in, file access and SSH keys, the hub and its nodes, two-factor authentication and this setting. Changing your own password or two-factor authentication always asks for it.',
        save: 'Save',
        saved: 'Saved. Every session follows it from its next action.',
        loadFailed: 'The setting could not be loaded.',
    },
};

addWords({ users });
