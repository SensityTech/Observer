import type { DrawableFacts } from '../api/generated/clothing/DrawableFacts';
import type { ClothingProjectView } from '../api/generated/clothing/ClothingProjectView';
import type { Issue } from '../api/generated/clothing/Issue';
import type { Item } from '../api/generated/clothing/Item';
import type { Severity } from '../api/generated/clothing/Severity';
import type { TxdStore } from '../api/generated/clothing/TxdStore';
import type { Messages } from '../i18n/en';
import { formatBytes, formatNumber } from '../i18n/format';
import type { GarmentLook } from './GarmentsView';
import { toneOf, type Gauge } from './Gauges';
import { fullness } from './model';

const pow2 = (side: number) => side > 0 && (side & (side - 1)) === 0;

/** The largest file FiveM streams. */
const STREAM_LIMIT = 16 * 1024 * 1024;

/** Each item's place, by its id: the view gives them in the order of the items. */
export const positionsOf = (view: ClothingProjectView) =>
    Object.fromEntries(
        view.project.items.flatMap((item, index) => {
            const position = view.positions[index];
            return position === null || position === undefined ? [] : [[item.id, position]];
        }),
    ) as Record<string, number>;

/** The items an issue is about: one, several (the same model twice), or none (a pack, the budget). */
export const itemsOf = (issue: Issue): string[] =>
    'itemId' in issue ? [issue.itemId] : 'itemIds' in issue ? issue.itemIds : [];

/** Each garment's worst finding: an error, else a warning; notes leave no mark on the card. */
export function worstFindings(view: ClothingProjectView) {
    const worst = new Map<string, 'error' | 'warning'>();
    for (const finding of view.findings) {
        if (finding.severity === 'message') {
            continue;
        }
        for (const id of itemsOf(finding.issue)) {
            if (finding.severity === 'error' || worst.get(id) === undefined) {
                worst.set(id, finding.severity);
            }
        }
    }
    return worst;
}

export const countBySeverity = (view: ClothingProjectView) => {
    const counts: Record<Severity, number> = { error: 0, warning: 0, message: 0 };
    for (const finding of view.findings) {
        counts[finding.severity] += 1;
    }
    return counts;
};

/** The four budgets the game sets, as the pack page shows them. */
export function gaugesOf(view: ClothingProjectView, t: Messages, locale = 'en'): Gauge[] {
    const words = t.clothing.gauges;
    const { budgets } = view;
    const fullest = budgets.slots.toSorted((a, b) => fullness(b) / b.cap - fullness(a) / a.cap)[0];
    const ymtUsed = Math.max(budgets.ymt.usedMale, budgets.ymt.usedFemale);
    const gauges: Gauge[] = [];
    if (fullest !== undefined) {
        const used = fullness(fullest);
        gauges.push({
            label: words.fullest,
            value: formatNumber(locale, used),
            of: words.of(formatNumber(locale, fullest.cap)),
            share: used / fullest.cap,
            note: words.left(
                t.clothing.slots[fullest.slot],
                t.clothing.genders[fullest.gender],
                fullest.cap - used,
            ),
            tone: toneOf(used, fullest.cap),
        });
    }
    gauges.push(
        budgets.ymt.free === null
            ? {
                  label: words.ymt,
                  value: formatNumber(locale, ymtUsed),
                  of: words.perGender,
                  share: 0,
                  note: words.unknownBuild,
                  tone: 'ok',
              }
            : {
                  label: words.ymt,
                  value: formatNumber(locale, ymtUsed),
                  of: words.of(
                      `${budgets.ymt.approximate ? '~' : ''}${formatNumber(locale, budgets.ymt.free)}`,
                  ),
                  share: budgets.ymt.free === 0 ? 1 : ymtUsed / budgets.ymt.free,
                  note: words.ymtNote(view.project.options.gamebuild),
                  tone: toneOf(ymtUsed, budgets.ymt.free),
              },
        dictionariesGauge(budgets.textureDictionaries, budgets.txdStore, t, locale),
    );
    const largest = budgets.largestTextureFile;
    if (largest !== null) {
        gauges.push({
            label: words.largest,
            value: formatBytes(locale, largest.bytes),
            of: words.of(formatBytes(locale, STREAM_LIMIT)),
            share: largest.bytes / STREAM_LIMIT,
            note: largest.bytes > STREAM_LIMIT ? words.tooLarge : words.underLimit,
            tone: toneOf(largest.bytes, STREAM_LIMIT),
        });
    }
    return gauges;
}

/**
 * The resource's texture dictionaries against the game's TxdStore pool as the cfg grows it; where the
 * pool before the cfg was never measured (Enhanced), against nothing.
 */
function dictionariesGauge(used: number, pool: TxdStore, t: Messages, locale: string): Gauge {
    const words = t.clothing.gauges;
    const increase = formatNumber(locale, pool.increase);
    if (pool.base === null) {
        return {
            label: words.dictionaries,
            value: formatNumber(locale, used),
            of: '',
            share: 0,
            note: words.poolUnmeasured(increase),
            tone: 'ok',
        };
    }
    const size = pool.base + pool.increase;
    return {
        label: words.dictionaries,
        value: formatNumber(locale, used),
        of: words.of(formatNumber(locale, size)),
        share: used / size,
        note: words.pool(formatNumber(locale, pool.base), increase),
        tone: toneOf(used, size),
    };
}

/**
 * Which garments FiveM for GTAV Enhanced can draw: each with a Gen9 model of its own, or one carried
 * beside its Legacy model; reserved places and garments set aside left out, as the build does.
 */
export function gen9Of(view: ClothingProjectView) {
    const garments = view.project.items.filter((item) => item.kind !== 'dummy' && item.setAside === null);
    const missing = new Set(
        garments
            .filter((item) => {
                const own = item.asset === null ? undefined : view.facts[item.asset];
                return !(item.enhanced?.asset != null || (own?.kind === 'model' && own.enhanced));
            })
            .map((item) => item.id),
    );
    return { missing, covered: garments.length - missing.size, total: garments.length };
}

/** The Gen9 coverage as a gauge beside the budgets: over when the resource streams to Enhanced only. */
export const gen9Gauge = (
    coverage: ReturnType<typeof gen9Of>,
    view: ClothingProjectView,
    t: Messages,
    locale = 'en',
): Gauge => {
    const words = t.clothing.gauges;
    const missing = coverage.total - coverage.covered;
    return {
        label: words.gen9,
        value: formatNumber(locale, coverage.covered),
        of: words.of(formatNumber(locale, coverage.total)),
        share: coverage.total === 0 ? 1 : coverage.covered / coverage.total,
        note: missing === 0 ? words.gen9All : words.gen9Missing(missing),
        tone: missing === 0 ? 'ok' : view.project.target === 'enhanced' ? 'over' : 'warn',
    };
};

/** The triangles a garment's model draws up close: its drawables' high levels summed; none until read. */
export const trianglesOf = (view: ClothingProjectView, item: Item) => {
    const model = item.asset === null ? undefined : view.facts[item.asset];
    if (model?.kind !== 'model' || model.details === null) {
        return null;
    }
    return model.details.reduce((sum, drawable) => sum + (drawable.lods[0] ?? 0), 0);
};

/** How many levels of detail a model's drawables reach, the high one counted; one when unread. */
export const levelsOf = (details: readonly DrawableFacts[] | null) =>
    Math.max(
        1,
        ...(details ?? []).map((drawable) => drawable.lods.filter((triangles) => triangles !== null).length),
    );

/** What the page shows of a garment beyond the project: picture, textures and measures. */
export function lookOf(view: ClothingProjectView, t: Messages, locale = 'en') {
    const words = t.clothing.facts;
    return (item: Item): GarmentLook => {
        const model = item.asset === null ? undefined : view.facts[item.asset];
        const facts: string[] = [];
        if (model !== undefined) {
            facts.push(formatBytes(locale, model.size));
            if (model.kind === 'model') {
                facts.push(words.drawables(model.drawables));
                const triangles = trianglesOf(view, item);
                if (triangles !== null) {
                    facts.push(words.triangles(triangles));
                }
                if (model.enhanced) {
                    facts.push(words.enhanced);
                }
            }
        }
        return {
            details: model?.kind === 'model' ? model.details : null,
            // The build makes no picture of a garment yet: its first texture stands for it.
            thumb: item.textures.find((texture) => texture.asset !== null)?.asset ?? null,
            facts,
            textures: item.textures.map((texture, index) => {
                const file = texture.asset === null ? undefined : view.facts[texture.asset];
                const first = file?.kind === 'textures' ? file.textures[0] : undefined;
                return {
                    id: texture.id,
                    name: first?.name ?? words.texture(index),
                    detail:
                        first === undefined
                            ? file === undefined
                                ? words.unread
                                : formatBytes(locale, file.size)
                            : words.texturePlain(
                                  first.width,
                                  first.height,
                                  first.format,
                                  formatBytes(locale, file?.size ?? 0),
                              ),
                    warn: first !== undefined && !(pow2(first.width) && pow2(first.height)),
                    thumb: texture.asset,
                    dummy: texture.kind === 'dummy',
                };
            }),
        };
    };
}
