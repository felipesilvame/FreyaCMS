import type { Locale } from '@/i18n';

export type Role = 'administrator' | 'editor' | 'author' | 'contributor' | 'subscriber';
export type PostKind = 'post' | 'page';
export type PostStatus = 'draft' | 'pending' | 'scheduled' | 'published' | 'trash';
export type RequestedStatus = 'draft' | 'pending' | 'scheduled' | 'published';
export type CommentStatus = 'pending' | 'approved' | 'spam' | 'trash';
export type MediaKind = 'image' | 'audio' | 'video' | 'document';
export type MenuLocation = 'primary' | 'mobile' | 'footer';
export type ThemeName = 'classic' | 'minimal' | 'editorial' | 'midnight';
export type FontName = 'sans' | 'serif' | 'mono';

export interface User {
    id: number;
    name: string;
    email: string;
    role: Role;
    bio: string | null;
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
    | 'list';

export interface PluginField {
    name: string;
    kind: PluginFieldKind;
    label: string;
    help: string;
    options: string[];
    fields: PluginField[];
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
}

export interface PluginPermissions {
    http: string[];
    storage: boolean;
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
    hooks: { post_saving: boolean; settings_saved: boolean; events: string[] };
    blocks: string[];
    has_settings: boolean;
    previous_version: string | null;
}

export type ColumnsBlock = { type: 'columns'; id: string; columns: Column[] };

export type Block = ContentBlock | ColumnsBlock;

export type BlockType = Block['type'];

export interface PageChrome {
    show_header: boolean;
    show_navigation: boolean;
    show_footer: boolean;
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
    theme: string;
    accent_color: string;
    font: string;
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
    menus: Partial<Record<MenuLocation, MenuNode[]>>;
    status: string | null;
    locale: Locale;
    [key: string]: unknown;
}
