/** The parts of a clothing resource's page. */
export const TABS = [
    'garments',
    'findings',
    'duplicates',
    'changes',
    'history',
    'formats',
    'settings',
] as const;
export type ClothingTab = (typeof TABS)[number];

/** A resource's page in the address: which part, and which garment it opens. */
export type ClothingSearch = { tab?: ClothingTab; item?: string };

export const clothingSearch = (search: Record<string, unknown>): ClothingSearch => ({
    tab: TABS.find((tab) => tab === search.tab),
    item: typeof search.item === 'string' && search.item !== '' ? search.item : undefined,
});
