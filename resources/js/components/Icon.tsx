import {
    AdjustmentsHorizontalIcon,
    ArrowDownOnSquareIcon,
    ArrowDownTrayIcon,
    ArrowLeftIcon,
    ArrowRightStartOnRectangleIcon,
    ArrowTopRightOnSquareIcon,
    ArrowUpTrayIcon,
    BanknotesIcon,
    Bars3BottomLeftIcon,
    Bars3Icon,
    BellIcon,
    BoltIcon,
    BuildingStorefrontIcon,
    CalendarDaysIcon,
    CalendarIcon,
    ChartBarIcon,
    ChatBubbleLeftRightIcon,
    CheckCircleIcon,
    CheckIcon,
    ClipboardDocumentListIcon,
    ClockIcon,
    CodeBracketIcon,
    Cog6ToothIcon,
    CreditCardIcon,
    CubeIcon,
    DocumentDuplicateIcon,
    DocumentIcon,
    DocumentTextIcon,
    EnvelopeIcon,
    ExclamationTriangleIcon,
    EyeIcon,
    FolderIcon,
    GiftIcon,
    GlobeAltIcon,
    HeartIcon,
    HomeIcon,
    InboxIcon,
    InformationCircleIcon,
    KeyIcon,
    LinkIcon,
    ListBulletIcon,
    LockClosedIcon,
    MagnifyingGlassIcon,
    MapPinIcon,
    PencilIcon,
    PencilSquareIcon,
    PhotoIcon,
    PlusIcon,
    PuzzlePieceIcon,
    ShoppingBagIcon,
    ShoppingCartIcon,
    StarIcon,
    SwatchIcon,
    TableCellsIcon,
    TagIcon,
    TicketIcon,
    TrashIcon,
    TruckIcon,
    UserCircleIcon,
    UsersIcon,
    XMarkIcon,
} from '@heroicons/react/24/outline';
import { usePage } from '@inertiajs/react';
import type { ComponentType, SVGProps } from 'react';
import type { IconSet, SharedProps } from '@/types';

/**
 * The admin's icons, by what they stand for. Heroicons draws them unless an icon pack plugin maps
 * the name to a glyph of its own. Plugins use the same names for their menu entries, so adding a
 * name here is all it takes to offer a new one (and docs/plugins.md lists them).
 */
const heroicons = {
    // The admin's own screens.
    dashboard: HomeIcon,
    posts: DocumentTextIcon,
    pages: DocumentDuplicateIcon,
    media: PhotoIcon,
    categories: FolderIcon,
    tags: TagIcon,
    comments: ChatBubbleLeftRightIcon,
    menus: Bars3BottomLeftIcon,
    themes: SwatchIcon,
    settings: Cog6ToothIcon,
    users: UsersIcon,
    plugins: PuzzlePieceIcon,
    webhooks: BoltIcon,
    profile: UserCircleIcon,
    website: GlobeAltIcon,
    'log-out': ArrowRightStartOnRectangleIcon,
    menu: Bars3Icon,

    // Actions and states.
    add: PlusIcon,
    edit: PencilSquareIcon,
    delete: TrashIcon,
    search: MagnifyingGlassIcon,
    view: EyeIcon,
    close: XMarkIcon,
    back: ArrowLeftIcon,
    check: CheckIcon,
    upload: ArrowUpTrayIcon,
    download: ArrowDownTrayIcon,
    import: ArrowDownOnSquareIcon,
    'external-link': ArrowTopRightOnSquareIcon,
    customize: AdjustmentsHorizontalIcon,
    info: InformationCircleIcon,
    warning: ExclamationTriangleIcon,
    published: CheckCircleIcon,
    draft: PencilIcon,
    pending: ClockIcon,
    scheduled: CalendarDaysIcon,

    // For what plugins add.
    store: BuildingStorefrontIcon,
    cart: ShoppingCartIcon,
    bag: ShoppingBagIcon,
    box: CubeIcon,
    orders: ClipboardDocumentListIcon,
    'credit-card': CreditCardIcon,
    money: BanknotesIcon,
    truck: TruckIcon,
    gift: GiftIcon,
    ticket: TicketIcon,
    chart: ChartBarIcon,
    table: TableCellsIcon,
    list: ListBulletIcon,
    document: DocumentIcon,
    inbox: InboxIcon,
    mail: EnvelopeIcon,
    bell: BellIcon,
    calendar: CalendarIcon,
    map: MapPinIcon,
    star: StarIcon,
    heart: HeartIcon,
    key: KeyIcon,
    lock: LockClosedIcon,
    link: LinkIcon,
    code: CodeBracketIcon,
} satisfies Record<string, ComponentType<SVGProps<SVGSVGElement>>>;

export type IconName = keyof typeof heroicons;

export const iconNames = Object.keys(heroicons) as IconName[];

export function isIconName(name: string | null | undefined): name is IconName {
    return typeof name === 'string' && Object.hasOwn(heroicons, name);
}

interface Props {
    name: IconName;
    className?: string;
    /** Draw with this set instead of the site's, as the icon chooser does. `null` is the built-in set. */
    set?: IconSet | null;
}

export default function Icon({ name, className = 'size-5', set }: Props) {
    const chosen = usePage<SharedProps>().props.icons;
    const icons = set === undefined ? chosen : set;
    const symbol = icons?.map[name];

    // The sprite was rebuilt from plain shapes when its plugin was installed, and a symbol
    // referenced this way can't run scripts or load anything.
    if (icons && symbol) {
        return (
            <svg className={`shrink-0 ${className}`} fill="currentColor" aria-hidden="true">
                <use href={`${icons.sprite}#${symbol}`} />
            </svg>
        );
    }

    const Glyph = heroicons[name];

    return <Glyph className={`shrink-0 ${className}`} aria-hidden="true" />;
}
