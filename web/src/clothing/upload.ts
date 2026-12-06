import { newUpload, openArchive, uploadArchivePart, uploadFile } from '../api/clothing';

/** A zip goes in parts of this size, so that no single request carries a whole archive. */
const PART = 8 * 1024 * 1024;

/** A file and its path under what was dropped, as the names are read from both. */
export type Picked = { file: File; path: string };

const isZip = (picked: Picked) => picked.file.name.toLowerCase().endsWith('.zip');

/** Every file under what was dropped, folders walked through. */
export async function pickedFiles(
    items: DataTransferItemList | null,
    files: FileList | null,
): Promise<Picked[]> {
    const entries =
        items === null
            ? []
            : [...items].map((item) => item.webkitGetAsEntry()).filter((entry) => entry !== null);
    if (entries.length === 0) {
        return [...(files ?? [])].map((file) => ({ file, path: file.webkitRelativePath || file.name }));
    }
    const out: Picked[] = [];
    const walk = async (entry: FileSystemEntry): Promise<void> => {
        if (entry.isFile) {
            const file = await new Promise<File>((resolve, reject) =>
                (entry as FileSystemFileEntry).file(resolve, reject),
            );
            out.push({ file, path: entry.fullPath.replace(/^\//, '') });
        } else if (entry.isDirectory) {
            const reader = (entry as FileSystemDirectoryEntry).createReader();
            for (;;) {
                // oxlint-disable-next-line no-await-in-loop -- a folder gives its entries a batch at a time, until none is left
                const batch = await new Promise<FileSystemEntry[]>((resolve, reject) =>
                    reader.readEntries(resolve, reject),
                );
                if (batch.length === 0) {
                    break;
                }
                // oxlint-disable-next-line no-await-in-loop -- the next batch is asked for once this one is read
                await Promise.all(batch.map(walk));
            }
        }
    };
    await Promise.all(entries.map(walk));
    return out;
}

/** Sends what was dropped into a new upload, files one by one and a zip in parts, then opens it. */
export async function send(files: readonly Picked[], onProgress: (sent: number, total: number) => void) {
    const total = files.reduce((sum, one) => sum + one.file.size, 0);
    let sent = 0;
    const upload = await newUpload();
    // One request at a time: a zip's parts must arrive in order, and the server reads each as it comes.
    for (const one of files) {
        if (isZip(one)) {
            for (let offset = 0; offset < one.file.size; offset += PART) {
                const part = one.file.slice(offset, offset + PART);
                // oxlint-disable-next-line no-await-in-loop -- each part is appended where the last one ended
                await uploadArchivePart(upload.id, offset, part);
                sent += part.size;
                onProgress(sent, total);
            }
            // oxlint-disable-next-line no-await-in-loop -- the archive opens once all its parts are in
            await openArchive(upload.id);
        } else {
            // oxlint-disable-next-line no-await-in-loop -- one file at a time, so that progress means bytes on the server
            await uploadFile(upload.id, one.path, one.file);
            sent += one.file.size;
            onProgress(sent, total);
        }
    }
    return upload.id;
}
