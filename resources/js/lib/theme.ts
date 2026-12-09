import { usePage } from '@inertiajs/react';
import type { CSSProperties } from 'react';
import { useEffect } from 'react';
import type { SharedProps, ThemeDesign, ThemeFont, ThemeLook } from '@/types';

/** The custom properties that dress a `data-theme` element in a theme. resources/css/app.css reads them. */
export function themeStyle(look: ThemeLook): CSSProperties {
    const { colors, typography, stacks } = look;

    return {
        '--site-bg': colors.background,
        '--site-fg': colors.text,
        '--site-muted': colors.muted,
        '--site-surface': colors.surface,
        '--site-border': colors.border,
        '--accent': colors.accent,
        '--site-font-body': stacks.body,
        '--site-font-heading': stacks.heading,
        '--site-base-scale': String(typography.base_size / 16),
        '--site-line-height': String(typography.line_height),
        '--site-body-weight': String(typography.body_weight),
        '--site-heading-scale': String(typography.heading_scale),
        '--site-heading-weight': String(typography.heading_weight),
        '--site-heading-style': typography.heading_style,
        '--site-heading-transform': typography.heading_transform,
    } as CSSProperties;
}

/** A theme with the owner's changes on top, as the server works it out once they are saved. */
export function lookOf(
    theme: string,
    defaults: ThemeDesign<true>,
    changes: ThemeDesign,
    fonts: ThemeFont[],
): ThemeLook {
    const typography = { ...defaults.typography, ...present(changes.typography) };
    const font = (id: string | null) => fonts.find((candidate) => candidate.id === id);
    const body = font(typography.body_font) ?? fonts[0];
    const heading = font(typography.heading_font) ?? body;

    return {
        theme,
        colors: { ...defaults.colors, ...present(changes.colors) },
        typography,
        layout: { ...defaults.layout, ...present(changes.layout) },
        stacks: { body: body.stack, heading: heading.stack },
        stylesheets: [body, heading].flatMap((used) => (used.stylesheet ? [used.stylesheet] : [])),
    };
}

/** The tokens that were given a value. */
function present<T extends object>(tokens: T): { [K in keyof T]?: NonNullable<T[K]> } {
    return Object.fromEntries(Object.entries(tokens).filter(([, value]) => value !== null && value !== '')) as {
        [K in keyof T]?: NonNullable<T[K]>;
    };
}

/** Load the stylesheets that declare a theme's fonts, each once. The files arrive when text first uses them. */
export function useThemeFonts(stylesheets: string[]) {
    const wanted = stylesheets.join('\n');

    useEffect(() => {
        for (const href of wanted.split('\n').filter(Boolean)) {
            const loaded = Array.from(document.styleSheets).some(
                (sheet) => sheet.ownerNode instanceof Element && sheet.ownerNode.getAttribute('href') === href,
            );

            if (!loaded) {
                const link = document.createElement('link');
                link.rel = 'stylesheet';
                link.href = href;
                document.head.appendChild(link);
            }
        }
    }, [wanted]);
}

/** The site's active theme, ready to spread on the element that wears it. */
export function useSiteTheme(): { look: ThemeLook; style: CSSProperties } {
    const { theme } = usePage<SharedProps>().props;

    useThemeFonts(theme.stylesheets);

    return { look: theme, style: themeStyle(theme) };
}
