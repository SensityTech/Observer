type Ask = (leave: () => void) => void;

let ask: Ask | null = null;

/** Has `next` asked before the page is left by `leavePage`, until the function it gives back is called. */
export const askBeforeLeaving = (next: Ask) => {
    ask = next;
    return () => {
        if (ask === next) {
            ask = null;
        }
    };
};

/** Whether the page holds something unsaved, which goes with it. */
export const holdsUnsaved = () => ask !== null;

/** Leaves the page by other means than a link, once it has asked about what it holds unsaved. */
export const leavePage: Ask = (leave) => (ask === null ? leave() : ask(leave));
