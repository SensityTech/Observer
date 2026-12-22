export type Ask = (leave: () => void) => void;

/** One for each form of the page that holds something unsaved: the first asks for all of them. */
const asks: Ask[] = [];

/** Has `ask` called before the page is left by `leavePage`, until the function it gives back is. */
export const askBeforeLeaving = (ask: Ask) => {
    asks.push(ask);
    return () => {
        asks.splice(asks.indexOf(ask), 1);
    };
};

export const asksForAll = (ask: Ask) => asks[0] === ask;

/** Whether the page holds something unsaved, which goes with it. */
export const holdsUnsaved = () => asks.length > 0;

/** Leaves the page by other means than a link, once it has asked about what it holds unsaved. */
export const leavePage: Ask = (leave) => {
    const [ask] = asks;
    return ask === undefined ? leave() : ask(leave);
};
