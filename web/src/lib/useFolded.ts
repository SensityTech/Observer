import { useState } from 'react';

const read = (key: string) => {
    try {
        return localStorage.getItem(key) === 'folded';
    } catch {
        return false;
    }
};

/** Whether a part of the panel is folded, as this browser keeps it under `key`; open at first. */
export const useFolded = (key: string) => {
    const [folded, setFolded] = useState(() => read(key));
    const fold = (next: boolean) => {
        setFolded(next);
        try {
            if (next) {
                localStorage.setItem(key, 'folded');
            } else {
                localStorage.removeItem(key);
            }
        } catch {
            // Storage blocked: the choice lasts for this page only.
        }
    };
    return [folded, fold] as const;
};
