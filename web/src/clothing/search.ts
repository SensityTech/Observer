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

const ONLY = ['changed', 'findings', 'reserved', 'noGen9'] as const;

/** The garments shown, kept in the address so that a link shares the view and Back finds it again. */
export type GarmentFilters = {
    pack?: string;
    gender?: 'female';
    q?: string;
    only?: (typeof ONLY)[number];
    view?: 'places';
};

/** A resource's page in the address: which part, which garment it opens, and how the garments are narrowed. */
export type ClothingSearch = { tab?: ClothingTab; item?: string } & GarmentFilters;

const text = (value: unknown) => (typeof value === 'string' && value !== '' ? value : undefined);

export const clothingSearch = (search: Record<string, unknown>): ClothingSearch => ({
    tab: TABS.find((tab) => tab === search.tab),
    item: text(search.item),
    pack: text(search.pack),
    gender: search.gender === 'female' ? 'female' : undefined,
    q: text(search.q),
    only: ONLY.find((only) => only === search.only),
    view: search.view === 'places' ? 'places' : undefined,
});
