import { describe, expect, it } from 'vitest';

const sources = import.meta.glob<string>(
    ['../**/*.{ts,tsx}', '!../**/*.test.{ts,tsx}', '!../api/generated/**'],
    {
        query: '?raw',
        import: 'default',
        eager: true,
    },
);

const sections = Object.keys(import.meta.glob('./en/*.ts')).map((path) =>
    path.slice('./en/'.length, -'.ts'.length),
);

describe('the sections of en/', () => {
    // A section of en/ joins the catalog when its file loads: code that reads one without importing it
    // finds nothing there, and only on the pages that do not happen to load it first.
    it('should be imported by every file that reads them', () => {
        const unimported = Object.entries(sources).flatMap(([path, code]) =>
            sections
                .filter((section) => new RegExp(String.raw`\b(?:t|messages)\.${section}\b`).test(code))
                .filter(
                    (section) =>
                        !new RegExp(String.raw`^import '(?:\.\.?/)+(?:i18n/)?en/${section}';$`, 'm').test(
                            code,
                        ),
                )
                .map((section) => `${path} reads ${section}`),
        );

        expect(unimported).toEqual([]);
    });

    it('should each add themselves to the catalog under their own name', () => {
        const strays = Object.entries(sources)
            .map(([path, code]) => [path, code, /(?:^\.|\/i18n)\/en\/([^/]+)\.ts$/.exec(path)?.[1]] as const)
            .filter(
                ([, code, section]) =>
                    section !== undefined &&
                    (!code.includes(`export const ${section} = `) ||
                        !code.includes(`addWords({ ${section} });`)),
            )
            .map(([path]) => path);

        expect(sections.length).toBeGreaterThan(0);
        expect(strays).toEqual([]);
    });

    it('should all be loaded at once only by tests', () => {
        const loadingAll = Object.entries(sources)
            .filter(([, code]) => /from '(?:\.\.?\/)+(?:i18n\/)?english'/.test(code))
            .map(([path]) => path);

        expect(loadingAll).toEqual([]);
    });
});
