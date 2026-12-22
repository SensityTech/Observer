import type { LiveSample } from '../api/generated/LiveSample';

export const GB = 1024 ** 3;

/** A sample with `free` GB left on a disk of `total` GB; null when it did not measure the disk. */
export const diskSample = (ts: number, free: number | null, total = 100): LiveSample => ({
    ts,
    state: 'online',
    values: free === null ? { hostCpu: 12 } : { hostDiskFree: free * GB, hostDiskTotal: total * GB },
    children: [],
    cores: 16,
});
