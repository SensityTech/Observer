/**
 * What a player's game uploads, as Observer forwards it: the kind on one byte, the timestamp in
 * microseconds on eight, the length on four, little-endian, then the bytes
 * (`crates/observer-fxserver/src/views.rs`).
 */
export type ViewRecord =
    | { kind: 'frame' | 'key'; timestamp: number; data: Uint8Array }
    | { kind: 'settings'; settings: StreamSettings };

/** `death`: in a recording, when the player died, in µs on the clock of its frames. */
export type StreamSettings = { codec: string; width: number; height: number; death?: number };

const HEAD = 13;

export const readRecord = (buffer: ArrayBuffer): ViewRecord | null => {
    const found = recordAt(buffer, 0);
    return found === null || found.end !== buffer.byteLength ? null : found.record;
};

/** The records one after the other, as a recording keeps them, up to the first one it cannot read. */
export const readRecords = (buffer: ArrayBuffer): ViewRecord[] => {
    const records: ViewRecord[] = [];
    let offset = 0;
    while (offset < buffer.byteLength) {
        const found = recordAt(buffer, offset);
        if (found === null) {
            break;
        }
        records.push(found.record);
        offset = found.end;
    }
    return records;
};

const recordAt = (buffer: ArrayBuffer, offset: number): { record: ViewRecord; end: number } | null => {
    if (buffer.byteLength - offset < HEAD) {
        return null;
    }
    const head = new DataView(buffer, offset, HEAD);
    const length = head.getUint32(9, true);
    const end = offset + HEAD + length;
    if (end > buffer.byteLength) {
        return null;
    }
    const record = recordOf(
        head.getUint8(0),
        Number(head.getBigInt64(1, true)),
        new Uint8Array(buffer, offset + HEAD, length),
    );
    return record === null ? null : { record, end };
};

const recordOf = (kind: number, timestamp: number, data: Uint8Array): ViewRecord | null => {
    switch (kind) {
        case 0:
            return { kind: 'frame', timestamp, data };
        case 1:
            return { kind: 'key', timestamp, data };
        case 2: {
            const settings = readSettings(data);
            return settings === null ? null : { kind: 'settings', settings };
        }
        default:
            return null;
    }
};

const readSettings = (data: Uint8Array): StreamSettings | null => {
    try {
        const value: unknown = JSON.parse(new TextDecoder().decode(data));
        if (
            typeof value === 'object' &&
            value !== null &&
            'codec' in value &&
            'width' in value &&
            'height' in value &&
            typeof value.codec === 'string' &&
            typeof value.width === 'number' &&
            typeof value.height === 'number' &&
            value.width > 0 &&
            value.height > 0
        ) {
            const death = 'death' in value && typeof value.death === 'number' ? { death: value.death } : {};
            return { codec: value.codec, width: value.width, height: value.height, ...death };
        }
    } catch {
        return null;
    }
    return null;
};
