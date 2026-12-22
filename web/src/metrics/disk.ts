import type { LiveSample } from '../api/generated/LiveSample';

const GIGABYTE = 1024 ** 3;
/** Under this, whatever writes on the disk may fail at any moment. */
export const DISK_DANGER = 2 * GIGABYTE;

/** The disk of Observer's data folder, in bytes. */
export type Disk = { free: number; total: number };

/** The disk as a sample measured it; null in one that did not. */
export const diskOf = ({ values }: LiveSample): Disk | null =>
    values.hostDiskFree === undefined || values.hostDiskTotal === undefined
        ? null
        : { free: values.hostDiskFree, total: values.hostDiskTotal };

/**
 * Less than a tenth of the disk left, or than 20 GB on a large one. Once so, it takes a fifth more
 * room to be over: a file that comes and goes is no news.
 */
export const nearlyFull = ({ free, total }: Disk, was = false) =>
    free < Math.min(total / 10, 20 * GIGABYTE) * (was ? 1.2 : 1);

/** The disk's newest measure while it is nearly full, among `samples`, oldest first. */
export const fullDisk = (samples: readonly LiveSample[]): Disk | null => {
    let newest: Disk | null = null;
    let full = false;
    for (const sample of samples) {
        const disk = diskOf(sample);
        if (disk !== null) {
            newest = disk;
            full = nearlyFull(disk, full);
        }
    }
    return full ? newest : null;
};
