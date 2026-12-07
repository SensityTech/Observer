// What the French messages share: counts with French plurals and number grouping.

import { formatNumber, plural } from '../format';

export const count = (value: number, forms: { one: string; other: string }) =>
    `${formatNumber('fr', value)}\u00a0${plural('fr', value, forms)}`;

export const number = (value: number) => formatNumber('fr', value);

export const list = (items: string[]) => new Intl.ListFormat('fr', { type: 'conjunction' }).format(items);

/** `1er`, `2e`, `3e`. */
export const ordinal = (value: number) => `${number(value)}${value === 1 ? 'er' : 'e'}`;
