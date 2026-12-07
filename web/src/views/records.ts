/**
 * What a player's game uploads, as Observer forwards it: the kind on one byte, the timestamp in
 * microseconds on eight, the length on four, little-endian, then the bytes
 * (`crates/observer-fxserver/src/views.rs`).
 */
export type ViewRecord =
    | { kind: 'frame' | 'key'; timestamp: number; data: Uint8Array }
    | { kind: 'settings'; settings: StreamSettings };

export type StreamSettings = { codec: string; width: number; height: number };

const HEAD = 13;

export const readRecord = (buffer: ArrayBuffer): ViewRecord | null => {
    if (buffer.byteLength < HEAD) {
        return null;
    }
    const head = new DataView(buffer);
    const length = head.getUint32(9, true);
    if (HEAD + length !== buffer.byteLength) {
        return null;
    }
    const data = new Uint8Array(buffer, HEAD, length);
    const timestamp = Number(head.getBigInt64(1, true));
    switch (head.getUint8(0)) {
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
            return { codec: value.codec, width: value.width, height: value.height };
        }
    } catch {
        return null;
    }
    return null;
};
