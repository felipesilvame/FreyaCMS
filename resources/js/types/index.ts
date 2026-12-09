import type { Locale } from '@/i18n';

export type Role = 'administrator' | 'editor' | 'author' | 'contributor' | 'subscriber';
export type PostKind = 'post' | 'page';
export type PostStatus = 'draft' | 'pending' | 'scheduled' | 'published' | 'trash';
export type RequestedStatus = 'draft' | 'pending' | 'scheduled' | 'published';
export type CommentStatus = 'pending' | 'approved' | 'spam' | 'trash';
export type MediaKind = 'image' | 'audio' | 'video' | 'document';
export type MenuLocation = 'primary' | 'mobile' | 'footer';

export interface ThemeColors {
    background: string;
    text: string;
    muted: string;
    surface: string;
    border: string;
    accent: string;
}

export interface ThemeTypography {
    /** `sans`, `serif`, `mono`, or a plugin's font as `<plugin>:<font>`. */
    body_font: string;
    /** `null` uses the body font. */
    heading_font: string | null;
    /** Pixels. Every other size on the site scales with it. */
    base_size: number;
    line_height: number;
    body_weight: number;
    heading_scale: number;
    heading_weight: number;
    heading_style: 'normal' | 'italic';
    heading_transform: 'none' | 'uppercase';
}

export interface ThemeLayout {
    blog: 'sidebar' | 'centered' | 'grid';
    reading_width: 'normal' | 'wide';
}

type Optional<T> = { [K in keyof T]: T[K] | null };

/**
 * Design tokens. Every one is set in a theme's defaults; in what a site owner changed, the ones
 * left alone are `null`.
 */
export interface ThemeDesign<Complete extends boolean = false> {
    colors: Complete extends true ? ThemeColors : Optional<ThemeColors>;
    typography: Complete extends true ? ThemeTypography : Optional<ThemeTypography>;
    layout: Complete extends true ? ThemeLayout : Optional<ThemeLayout>;
}

/** A theme with every token decided, as the site shows it. */
export interface ThemeLook extends ThemeDesign<true> {
    /** The theme's id: a built-in name, or `<plugin>:<theme>`. */
    theme: string;
    /** The CSS `font-family` values of the body and heading fonts. */
    stacks: { body: string; heading: string };
    /** The stylesheets that load those fonts, when a plugin ships them. */
    stylesheets: string[];
}

export interface Theme {
    id: string;
    label: string;
    description: string;
    /** The plugin the theme came from. Built-in themes have none. */
    plugin: { slug: string; name: string; version: string } | null;
}

export interface ThemeFont {
    id: string;
    label: string;
    stack: string;
    stylesheet: string | null;
}

/** The glyphs an icon pack plugin offers in place of the admin's own. */
export interface IconSet {
    plugin: string;
    label: string;
    sprite: string;
    /** The admin's icon name to the id of the symbol in the sprite. */
    map: Record<string, string>;
}

export interface User {
    id: number;
    name: string;
    email: string;
    role: Role;
    bio: string | null;
    /** Roles plugins added, each as `<plugin slug>:<role>`. */
    plugin_roles?: string[] | null;
    email_verified_at: string | null;
    created_at: string;
    updated_at: string;
    posts_count?: number;
}

export type ButtonAlign = 'left' | 'center' | 'right';
export type ButtonVariant = 'primary' | 'secondary' | 'outline' | 'ghost';

export type ContentWidth = 'normal' | 'wide' | 'full';

/** Columns hold content blocks only, one level deep, the same as the server allows. */
export interface Column {
    id: string;
    blocks: ContentBlock[];
}

export type ContentBlock =
    | { type: 'paragraph'; id: string; html: string }
    | { type: 'heading'; id: string; level: number; text: string }
    | { type: 'image'; id: string; media_id: number | null; url: string; alt: string; caption: string }
    | { type: 'quote'; id: string; text: string; cite: string }
    | { type: 'list'; id: string; ordered: boolean; items: string[] }
    | { type: 'code'; id: string; language: string; code: string }
    | { type: 'embed'; id: string; url: string }
    | { type: 'html'; id: string; html: string }
    | {
          type: 'button';
          id: string;
          text: string;
          url: string;
          align?: ButtonAlign;
          variant?: ButtonVariant;
          full_width?: boolean;
      }
    | { type: 'separator'; id: string }
    | { type: 'content'; id: string }
    | PluginBlock;

/** A block type added by a plugin. `html` is what the plugin rendered when the block was last saved or previewed. */
export interface PluginBlock {
    type: 'plugin';
    id: string;
    plugin: string;
    block: string;
    version: string;
    data: PluginValues;
    html: string;
}

export type PluginFieldKind =
    | 'text'
    | 'textarea'
    | 'rich_text'
    | 'url'
    | 'image'
    | 'select'
    | 'toggle'
    | 'number'
    | 'color'
    | 'list'
    | 'reference';

export interface PluginField {
    name: string;
    kind: PluginFieldKind;
    label: string;
    help: string;
    options: string[];
    fields: PluginField[];
    /** Reference fields: the rows of the plugin's table the editor picks from. */
    choices?: { value: number; label: string }[];
}

export type PluginScalar = string | number | boolean | null;

export type PluginImage = {
    media_id: number | null;
    url: string;
    alt: string;
};

/** One entry of a list field. Lists can't nest, the same as the manifest allows. */
export type PluginItem = { [key: string]: PluginScalar | PluginImage };

export type PluginValue = PluginScalar | PluginImage | PluginItem[];

export type PluginValues = { [key: string]: PluginValue };

/** A block type an enabled plugin offers to the editor. */
export interface PluginBlockType {
    plugin: string;
    plugin_name: string;
    version: string;
    type: string;
    label: string;
    hint: string;
    fields: PluginField[];
    defaults: PluginValues;
    /** Rendered again for every visitor, instead of once when the post is saved. */
    dynamic?: boolean;
}

export interface PluginPermissions {
    http: string[];
    storage: boolean;
    database: boolean;
    mail: boolean;
    scripts: boolean;
}

export interface PluginHooks {
    post_saving: boolean;
    settings_saved: boolean;
    events: string[];
    filters: string[];
    schedule: ('hourly' | 'daily')[];
    sitemap: boolean;
    /** Whether the plugin prepares its data when it is turned on and after each update. */
    upgrade?: boolean;
    /** Whether the plugin offers its pages to the menu builder. */
    menu_links?: boolean;
}

export interface PluginSummary {
    slug: string;
    name: string;
    version: string;
    author: string;
    description: string;
    source: 'upload' | 'github' | 'folder';
    repository: string | null;
    enabled: boolean;
    needs_approval: boolean;
    permissions: PluginPermissions;
    hooks: PluginHooks;
    blocks: string[];
    has_settings: boolean;
    previous_version: string | null;
    /** Where the plugin's own pages live on the site, such as `/shop`. */
    mount: string | null;
    tables: number;
    routes: number;
    capabilities: string[];
    roles: string[];
    emits: string[];
    /** The looks, typefaces and icon set the plugin adds. */
    themes: string[];
    fonts: string[];
    icons: string | null;
    /** Whether it runs no code and asks for no permission. */
    passive: boolean;
    /** The plugin's first admin screen, once it is turned on. */
    home: string | null;
}

/** The links a plugin adds to the admin's sidebar, for the screens this user may open. */
export interface PluginMenu {
    plugin: string;
    name: string;
    items: { label: string; href: string; icon?: string | null }[];
}

/** A button on a plugin's admin screen: it either goes somewhere (`href`) or submits (`action`). */
export interface ScreenAction {
    label: string;
    href?: string;
    external?: boolean;
    action?: string;
    method?: ScreenMethod;
    data?: Record<string, unknown>;
    confirm?: string;
    tone?: 'primary' | 'secondary' | 'danger';
}

export type ScreenMethod = 'post' | 'put' | 'patch' | 'delete';

export type ScreenTone = 'neutral' | 'success' | 'warning' | 'danger' | 'info';

export type ScreenCell =
    | string
    | number
    | null
    | { text: string; href?: string; tone?: ScreenTone; image?: string; hint?: string };

export interface ScreenFilter {
    name: string;
    label: string;
    kind: 'search' | 'select';
    value: string;
    options?: ScreenOption[];
}

export interface ScreenOption {
    value: string;
    label: string;
}

export interface ScreenField {
    name: string;
    label: string;
    help?: string;
    kind:
        | 'text'
        | 'textarea'
        | 'number'
        | 'money'
        | 'email'
        | 'url'
        | 'date'
        | 'datetime'
        | 'select'
        | 'checkboxes'
        | 'toggle'
        | 'image'
        | 'images'
        | 'file'
        | 'hidden'
        | 'heading'
        | 'rows';
    options?: ScreenOption[];
    placeholder?: string;
    required?: boolean;
    min?: number;
    max?: number;
    step?: string;
    /** In a two-column form, 2 takes the full width. */
    span?: 1 | 2;
    /** For `file`: what the picker offers, like `.csv,text/csv`, and the largest file it takes. */
    accept?: string;
    max_kb?: number;
    /** For `rows`: the fields of each repeated row. */
    fields?: ScreenField[];
    add_label?: string;
}

export type ScreenValues = Record<string, unknown>;

export interface ScreenTable {
    type: 'table';
    title?: string;
    columns: { key: string; label: string; align?: 'left' | 'right' }[];
    rows: { id: string | number; cells: Record<string, ScreenCell>; actions?: ScreenAction[] }[];
    empty?: string;
    filters?: ScreenFilter[];
    pagination?: { page: number; pages: number; total: number };
    actions?: ScreenAction[];
}

export interface ScreenForm {
    type: 'form';
    title?: string;
    description?: string;
    action: string;
    method?: ScreenMethod;
    submit?: string;
    fields: ScreenField[];
    values: ScreenValues;
    columns?: 1 | 2;
    danger?: ScreenAction;
}

export interface ScreenChart {
    type: 'chart';
    title?: string;
    kind?: 'bar' | 'line';
    points: { label: string; value: number; display?: string }[];
}

/** One piece of a plugin's admin screen. The plugin sends data, and the admin draws it. */
export type ScreenComponent =
    | { type: 'notice'; tone?: 'info' | 'success' | 'warning' | 'danger'; title?: string; text: string }
    | {
          type: 'stats';
          items: { label: string; value: string; hint?: string; tone?: 'good' | 'bad' | 'neutral'; href?: string }[];
      }
    | ScreenChart
    | ScreenTable
    | ScreenForm
    | { type: 'details'; title?: string; items: { label: string; value: ScreenCell }[] }
    | { type: 'html'; title?: string; html: string }
    | { type: 'actions'; items: ScreenAction[] }
    | { type: 'columns'; columns: ScreenComponent[][] }
    | { type: 'card'; title?: string; view: ScreenComponent[] };

export interface Screen {
    title: string;
    subtitle?: string;
    back?: { label: string; href: string };
    tabs?: { label: string; href: string; active?: boolean }[];
    actions?: ScreenAction[];
    view: ScreenComponent[];
}

export interface Webhook {
    id: number;
    name: string;
    url: string;
    secret: string;
    events: string[];
    enabled: boolean;
    last_status: number | null;
    last_delivered_at: string | null;
    failures: number;
}

/** The width ratio of each column, from left to right. Missing means equal widths. */
export type ColumnLayout = '1-1' | '1-2' | '2-1' | '1-1-1' | '1-2-1' | '2-1-1' | '1-1-2';

export type ColumnsBlock = { type: 'columns'; id: string; columns: Column[]; layout?: ColumnLayout };

export type Block = ContentBlock | ColumnsBlock;

export type BlockType = Block['type'];

export interface PageChrome {
    show_header: boolean;
    show_navigation: boolean;
    show_footer: boolean;
}

/** The frame a plugin chose for one of its pages, with the menus it shows in place of the site's. */
export interface PluginPageChrome extends PageChrome {
    menus: Partial<Record<MenuLocation, MenuNode[]>>;
}

/** Links a plugin offers to the menu builder, such as a shop's categories. */
export interface PluginLinkGroup {
    plugin: string;
    label: string;
    links: { label: string; url: string }[];
}

export interface PageLayout extends PageChrome {
    show_title: boolean;
    content_width: ContentWidth;
}

/** A page others can inherit from, with the layout it imposes on them. */
export interface TemplateChoice extends PageLayout {
    id: number;
    title: string;
}

export interface Media {
    id: number;
    user_id: number | null;
    disk: string;
    path: string;
    file_name: string;
    mime_type: string;
    kind: MediaKind;
    size: number;
    width: number | null;
    height: number | null;
    title: string | null;
    alt: string | null;
    caption: string | null;
    created_at: string;
    updated_at: string;
    user?: User | null;
}

export interface Category {
    id: number;
    parent_id: number | null;
    name: string;
    slug: string;
    description: string | null;
    posts_count?: number;
}

export interface Tag {
    id: number;
    name: string;
    slug: string;
}

export interface Post extends PageLayout {
    id: number;
    author_id: number;
    featured_media_id: number | null;
    kind: PostKind;
    status: PostStatus;
    title: string;
    slug: string;
    excerpt: string | null;
    blocks: Block[];
    is_template: boolean;
    template_id: number | null;
    meta_title: string | null;
    meta_description: string | null;
    comments_enabled: boolean;
    menu_order: number;
    published_at: string | null;
    created_at: string;
    updated_at: string;
    author?: User;
    featured_media?: Media | null;
    categories?: Category[];
    tags?: Tag[];
    comments_count?: number;
}

export interface PostRevision {
    id: number;
    post_id: number;
    user_id: number | null;
    title: string;
    excerpt: string | null;
    blocks: Block[];
    created_at: string;
    user?: User | null;
}

export interface Comment {
    id: number;
    post_id: number;
    user_id: number | null;
    parent_id: number | null;
    author_name: string;
    author_email: string | null;
    author_url: string | null;
    body: string;
    status: CommentStatus;
    created_at: string;
    post?: Post;
    user?: User | null;
}

export interface MenuItem {
    id: number;
    menu_id: number;
    parent_id: number | null;
    post_id: number | null;
    label: string;
    url: string | null;
    opens_in_new_tab: boolean;
    sort_order: number;
}

export interface Menu {
    id: number;
    name: string;
    location: MenuLocation | null;
    items?: MenuItem[];
}

export interface MenuNode {
    id: number;
    label: string;
    url: string;
    opens_in_new_tab: boolean;
    children: MenuNode[];
}

export interface SiteSettings {
    site_title: string;
    tagline: string;
    /** The theme chosen. `theme` in the shared props is what is shown, which differs once its plugin is gone. */
    theme: string;
    icon_pack: string | null;
    posts_per_page: number;
    comments_enabled: boolean;
    comment_moderation: boolean;
    allow_guest_comments: boolean;
    show_comments_closed: boolean;
    front_page_id: number | null;
    show_author: boolean;
    footer_text: string;
    registration_enabled: boolean;
    error_pages: { client: PageChrome; server: PageChrome };
}

export interface Permissions {
    posts: boolean;
    create_posts: boolean;
    pages: boolean;
    media: boolean;
    upload: boolean;
    terms: boolean;
    comments: boolean;
    settings: boolean;
    appearance: boolean;
    users: boolean;
    plugins: boolean;
}

export interface PaginationLink {
    url: string | null;
    label: string;
    active: boolean;
}

export interface Paginated<T> {
    data: T[];
    links: PaginationLink[];
    current_page: number;
    last_page: number;
    per_page: number;
    from: number | null;
    to: number | null;
    total: number;
}

export interface SharedProps {
    auth: { user: User | null; can: Permissions };
    site: SiteSettings;
    theme: ThemeLook;
    /** The icon pack the admin draws with, for signed-in users. `null` is the built-in set. */
    icons: IconSet | null;
    menus: Partial<Record<MenuLocation, MenuNode[]>>;
    status: string | null;
    locale: Locale;
    plugins: { menus: PluginMenu[]; scripts: string[] };
    [key: string]: unknown;
}
