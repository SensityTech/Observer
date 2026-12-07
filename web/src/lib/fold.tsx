import { Fragment } from 'react';

/** After a slash, a backslash, a colon, a dot or a query's marks, before the next piece. */
const SEPARATORS = /(?<=[/\\:.?&=])(?=[^/\\:.?&=])/;

/**
 * A long address, path or name that folds after its separators before it folds anywhere else.
 * Its element takes `[overflow-wrap:anywhere]`, which then only cuts a piece too long for a line.
 */
export const fold = (text: string, after: RegExp = SEPARATORS) => {
    let at = 0;
    return text.split(after).map((piece) => {
        const start = at;
        at += piece.length;
        return (
            <Fragment key={start}>
                {start > 0 && <wbr />}
                {piece}
            </Fragment>
        );
    });
};

/** A name in code: between the words of a camelCase name, and after its separators or underscores. */
export const CODE_NAME = /(?<=[a-z])(?=[A-Z])|(?<=[/\\:.?&=_])(?=[^/\\:.?&=_])/;
