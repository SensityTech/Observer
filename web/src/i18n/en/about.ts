import { addWords } from '../catalog';
import { count } from '../en';

export const about = {
    title: 'About',
    gloss: 'This build of Observer, and the software it is made with.',
    build: 'This build',
    version: 'Version',
    commit: 'Commit',
    development: 'Development build',
    commitDate: 'Commit date',
    platform: 'Platform',
    profile: 'Profile',
    profiles: { release: 'Release', debug: 'Debug' },
    systems: { windows: 'Windows', linux: 'Linux' },
    thirdParty: 'Third-party software',
    counts: (crates: number, npm: number) =>
        `${count(crates, { one: 'crate', other: 'crates' })} · ${count(npm, { one: 'npm package', other: 'npm packages' })}`,
    search: 'Search by name or licence',
    ecosystems: { crate: 'Crates', npm: 'npm packages' },
    name: 'Name',
    licence: 'Licence',
    noLicence: 'None declared',
    licenceText: 'Licence text',
    textOf: (name: string, version: string) => `Licence text of ${name} ${version}`,
    repository: 'Repository',
    fromSpdx: 'Text from the SPDX licence list: the package ships none.',
    noMatch: 'No package matches the search.',
    missing: 'This build carries no licence list. cargo xtask web and cargo xtask dist write it.',
    loadFailed: 'The licence list could not be loaded.',
};

addWords({ about });
