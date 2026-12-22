import { Search } from 'lucide-react';
import { useState, type ReactNode } from 'react';

import { cn } from '../lib/cn';
import { Button } from './Button';
import { TextField } from './Field';

/** A search the API answers: sent by Enter or by its button, and cleared by another while it is on. */
export function SearchForm({
    words,
    hint,
    refused,
    search,
    className,
    children,
    onSearch,
}: {
    words: { search: string; submit: string; clear: string };
    hint: string;
    /** Why the API refused what was typed, said under the field. */
    refused: string | null;
    /** The search under way, empty for none. */
    search: string;
    className?: string;
    /** What the form holds above its field. */
    children?: ReactNode;
    onSearch: (search: string) => void;
}) {
    const [draft, setDraft] = useState(search);
    return (
        <form
            className={cn('flex flex-wrap items-start gap-3', className)}
            onSubmit={(event) => {
                event.preventDefault();
                onSearch(draft.trim());
            }}
        >
            {children}
            <TextField
                label={words.search}
                hint={hint}
                error={refused ?? undefined}
                type="search"
                value={draft}
                spellCheck={false}
                autoCapitalize="none"
                autoComplete="off"
                className="min-w-0 flex-1 basis-72"
                inputClassName="pl-8.5"
                after={
                    <Search
                        size={16}
                        strokeWidth={1.5}
                        className="pointer-events-none absolute top-1/2 left-2.75 -translate-y-1/2 text-ink-3"
                        aria-hidden="true"
                    />
                }
                onChange={(event) => setDraft(event.target.value)}
            />
            <div className="flex gap-2 pt-6.5 max-md:w-full max-md:pt-0 max-md:[&>button]:flex-1">
                <Button type="submit" icon={Search}>
                    {words.submit}
                </Button>
                {search !== '' && (
                    <Button
                        tone="ghost"
                        onClick={() => {
                            setDraft('');
                            onSearch('');
                        }}
                    >
                        {words.clear}
                    </Button>
                )}
            </div>
        </form>
    );
}
