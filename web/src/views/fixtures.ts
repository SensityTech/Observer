/** A record as a player's game writes it, for tests. */
export const record = (kind: number, timestamp: number, data: Uint8Array) => {
    const buffer = new ArrayBuffer(13 + data.byteLength);
    const head = new DataView(buffer);
    head.setUint8(0, kind);
    head.setBigInt64(1, BigInt(timestamp), true);
    head.setUint32(9, data.byteLength, true);
    new Uint8Array(buffer, 13).set(data);
    return buffer;
};

export const settingsRecord = (value: unknown) =>
    record(2, 0, new TextEncoder().encode(JSON.stringify(value)));
