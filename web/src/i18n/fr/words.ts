// What the French messages share: counts with French plurals and number grouping.

import { formatNumber, plural } from '../format';

export const count = (value: number, forms: { one: string; other: string }) =>
    `${formatNumber('fr', value)} ${plural('fr', value, forms)}`;

export const number = (value: number) => formatNumber('fr', value);
