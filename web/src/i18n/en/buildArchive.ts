import type { ArchiveJobKind } from '../../api/generated/ArchiveJobKind';
import type { ArchiveSettingsProblem } from '../../api/generated/ArchiveSettingsProblem';
import type { KeepMode } from '../../api/generated/KeepMode';
import type { KeptKind } from '../../api/generated/KeptKind';
import type { KeptSource } from '../../api/generated/KeptSource';
import { addWords } from '../catalog';

export const buildArchive = {
    title: 'Build archive',
    loading: 'Reading the build archive',
    intro: "Cfx.re only offers the builds under its support policy. Observer keeps each build's archive as Cfx.re served it, as soon as Cfx.re offers it, so that the build stays installable once Cfx.re stops offering it.",
    used: (bytes: string) => `${bytes} kept`,
    usedOf: (bytes: string, budget: string) => `${bytes} kept of ${budget}`,
    import: 'Import…',
    look: 'Look now',
    off: 'The archive downloads nothing: its mode is off in Settings, FXServer builds.',
    checkFailed:
        "Cfx.re's catalog could not be read at the last look: what it offers is as the look before found it.",
    overBudget: (builds: string) =>
        `${builds} builds the archive should keep do not fit its disk budget. Raise the budget in Settings, FXServer builds.`,
    jobs: {
        download: (build: string) => `Downloading build ${build} from Cfx.re`,
        import: (build: string) => `Importing build ${build}`,
        copy: (build: string) => `Copying build ${build}, installed here`,
    } satisfies Record<ArchiveJobKind, (build: string) => string>,
    queued: (builds: string) => `${builds} more to come`,
    lastFailed: (build: string, reason: string) => `Build ${build} was not kept: ${reason}`,
    empty: 'The archive keeps no build of this edition yet.',
    kept: 'Kept as',
    cfx: 'Cfx.re',
    kinds: {
        zip: 'server.zip',
        sevenZip: 'server.7z',
        tarXz: 'fx.tar.xz',
        folder: 'Folder copy',
    } satisfies Record<KeptKind, string>,
    sources: {
        cfx: 'from Cfx.re',
        import: 'imported',
        installed: 'from this host',
    } satisfies Record<KeptSource, string>,
    offered: 'Offered',
    noLongerOffered: 'No longer offered',
    supportEnds: (date: string) => `support ends ${date}`,
    pinned: 'Pinned',
    install: 'Install',
    pin: 'Pin',
    unpin: 'Unpin',
    pinBuild: (build: string) => `Pin build ${build}`,
    unpinBuild: (build: string) => `Unpin build ${build}`,
    remove: 'Remove',
    removeBuild: (build: string) => `Remove build ${build} from the archive`,
    importDialog: {
        title: 'Import into the build archive',
        about: 'An archive Cfx.re served, server.zip or server.7z on Windows, fx.tar.xz on Linux, or a build folder you already have. Observer checks it as an install would, its signature included, then keeps a copy: the original is only read.',
        path: 'Archive or folder',
        pathHint: 'A full path on this host.',
        confirm: 'Import',
        started: (build: string) => `The import of build ${build} into the archive started.`,
    },
    removeDialog: {
        title: (build: string) => `Remove build ${build} from the archive?`,
        frees: (bytes: string) => `This frees ${bytes}.`,
        lastCopy:
            'Cfx.re no longer offers this build: this copy is the last one, and nothing can download it again. Remove it anyway.',
        downloadedAgain: 'Cfx.re still offers it: the archive downloads it again if its mode wants it.',
        confirm: 'Remove',
        removed: (build: string) => `Build ${build} was removed from the archive.`,
    },
    ownerOnly: 'Only the owner changes the build archive.',
    changedElsewhere:
        'These settings were changed in another session. Discard your changes to see theirs, then make yours again.',
    saved: 'The build archive settings are saved.',
    discarded: 'Your changes were discarded.',
    modes: {
        off: 'Off',
        current: 'Current and installed',
        every: 'Every build',
    } satisfies Record<KeepMode, string>,
    gib: 'GB',
    mibPerSecond: 'MB/s',
    defaultFolder: 'build-archive, in the data folder',
    folderInUse: (folder: string) => `Builds are kept in ${folder}.`,
    folderPending: (folder: string) =>
        `Builds are kept in ${folder} until Observer starts again, when it takes the new folder. Move the kept builds there to keep them.`,
    problems: {
        tooLong: 'This path is too long.',
        outOfRange: 'Out of range.',
        notAbsolute: 'Give a full path, from a drive letter or from /.',
        ownFolder:
            "This folder is Observer's own, its artifacts folder or a server's folder, or holds one of them.",
        invalid: 'This is not a path Observer can use.',
    } satisfies Record<ArchiveSettingsProblem, string>,
};

addWords({ buildArchive });
