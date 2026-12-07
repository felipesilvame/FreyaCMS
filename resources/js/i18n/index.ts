import { usePage } from '@inertiajs/react';
import { Fragment, createElement, useMemo } from 'react';
import type { ReactNode } from 'react';
import { formatDate as formatDateIn } from '@/lib/utils';
import en from './en';
import type { Messages } from './en';
import es from './es';

interface LocaleDefinition {
    /** The language's own name, as shown in the switcher. */
    label: string;
    /** The BCP 47 tag used for dates and numbers. */
    tag: string;
    messages: Messages;
}

/**
 * To add a language: write its dictionary, register it here, add it to `Locale` in src/support/locale.rs,
 * and give the server its messages in `lang/` (see src/support/lang.rs).
 */
export const locales = {
    en: { label: 'English', tag: 'en-US', messages: en },
    es: { label: 'Español', tag: 'es', messages: es },
} satisfies Record<string, LocaleDefinition>;

export type Locale = keyof typeof locales;

export const fallbackLocale: Locale = 'en';

type Leaves<T, Prefix extends string = ''> = {
    [K in keyof T & string]: T[K] extends string ? `${Prefix}${K}` : Leaves<T[K], `${Prefix}${K}.`>;
}[keyof T & string];

/** Every dictionary entry as a dot path, such as `posts.page.new`. */
export type MessageKey = Leaves<Messages>;

export type MessageParams = Record<string, string | number>;

export type MessageTags = Record<string, (chunk: string) => ReactNode>;

export interface I18n {
    locale: Locale;
    /** Translate a key, filling `:name` placeholders and choosing a `one|many` form from `count`. */
    t: (key: MessageKey, params?: MessageParams) => string;
    /** Like `t`, for messages whose `<tag>text</tag>` parts become elements such as links. */
    rich: (key: MessageKey, tags: MessageTags, params?: MessageParams) => ReactNode;
    formatDate: (value: string | null | undefined, withTime?: boolean) => string;
}

export function isLocale(value: unknown): value is Locale {
    return typeof value === 'string' && value in locales;
}

function lookup(messages: Messages, key: MessageKey): string {
    let node: unknown = messages;

    for (const part of key.split('.')) {
        node = (node as Record<string, unknown> | undefined)?.[part];
    }

    return typeof node === 'string' ? node : key;
}

function choose(message: string, params: MessageParams): string {
    if (typeof params.count !== 'number' || !message.includes('|')) {
        return message;
    }

    const [one, many] = message.split('|');

    return params.count === 1 ? one : many;
}

function fill(message: string, params: MessageParams): string {
    return message.replace(/:(\w+)/g, (placeholder, name: string) =>
        name in params ? String(params[name]) : placeholder,
    );
}

export function createI18n(locale: Locale): I18n {
    const { messages, tag }: LocaleDefinition = locales[locale];

    const t = (key: MessageKey, params: MessageParams = {}) => fill(choose(lookup(messages, key), params), params);

    // Tags are split before placeholders are filled, so markup inside a value is never treated as a tag.
    const rich = (key: MessageKey, tags: MessageTags, params: MessageParams = {}) => {
        const message = choose(lookup(messages, key), params);
        const nodes: ReactNode[] = [];
        let cursor = 0;

        for (const match of message.matchAll(/<(\w+)>(.*?)<\/\1>/g)) {
            const [whole, name, inner] = match;
            const chunk = fill(inner, params);

            if (match.index > cursor) {
                nodes.push(fill(message.slice(cursor, match.index), params));
            }

            nodes.push(createElement(Fragment, { key: match.index }, tags[name]?.(chunk) ?? chunk));
            cursor = match.index + whole.length;
        }

        if (cursor < message.length) {
            nodes.push(fill(message.slice(cursor), params));
        }

        return nodes;
    };

    return {
        locale,
        t,
        rich,
        formatDate: (value, withTime = false) => formatDateIn(value, withTime, tag),
    };
}

/** The translator for the language the server resolved for this visitor. */
export function useI18n(): I18n {
    // Error pages may arrive without shared props, so the locale is not assumed to be present.
    const { locale } = usePage().props;
    const resolved = isLocale(locale) ? locale : fallbackLocale;

    return useMemo(() => createI18n(resolved), [resolved]);
}
