import { Link } from '@inertiajs/react';
import type {
    ButtonHTMLAttributes,
    InputHTMLAttributes,
    ReactNode,
    SelectHTMLAttributes,
    TextareaHTMLAttributes,
} from 'react';
import Icon from '@/components/Icon';
import { useI18n } from '@/i18n';
import type { MessageKey } from '@/i18n';
import { cn } from '@/lib/utils';
import type { CommentStatus, PostKind, PostStatus, Role } from '@/types';

type Variant = 'primary' | 'secondary' | 'danger' | 'ghost';

const variants: Record<Variant, string> = {
    primary: 'bg-slate-900 text-white hover:bg-slate-700 disabled:bg-slate-400',
    secondary: 'border border-slate-300 bg-white text-slate-800 hover:bg-slate-50',
    danger: 'border border-red-200 bg-white text-red-700 hover:bg-red-50',
    ghost: 'text-slate-600 hover:bg-slate-100 hover:text-slate-900',
};

const base =
    'inline-flex items-center justify-center gap-2 rounded-md px-3 py-2 text-sm font-medium transition disabled:cursor-not-allowed disabled:opacity-60';

export function Button({
    variant = 'primary',
    className,
    type = 'button',
    ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: Variant }) {
    return <button type={type} className={cn(base, variants[variant], className)} {...props} />;
}

export function LinkButton({
    href,
    variant = 'primary',
    className,
    children,
}: {
    href: string;
    variant?: Variant;
    className?: string;
    children: ReactNode;
}) {
    return (
        <Link href={href} className={cn(base, variants[variant], className)}>
            {children}
        </Link>
    );
}

export function Field({
    label,
    error,
    hint,
    children,
    className,
}: {
    label?: string;
    error?: string;
    hint?: string;
    children: ReactNode;
    className?: string;
}) {
    return (
        <label className={cn('flex flex-col gap-1.5', className)}>
            {label && <span className="text-sm font-medium text-slate-700">{label}</span>}
            {children}
            {hint && !error && <span className="text-xs text-slate-500">{hint}</span>}
            {error && <span className="text-xs text-red-600">{error}</span>}
        </label>
    );
}

export const inputClass =
    'w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 shadow-sm placeholder:text-slate-400 focus:border-slate-500 focus:ring-2 focus:ring-slate-200 focus:outline-none disabled:bg-slate-50';

export function Input({ className, ...props }: InputHTMLAttributes<HTMLInputElement>) {
    return <input className={cn(inputClass, className)} {...props} />;
}

export function Textarea({ className, ...props }: TextareaHTMLAttributes<HTMLTextAreaElement>) {
    return <textarea className={cn(inputClass, 'min-h-24', className)} {...props} />;
}

export function Select({ className, ...props }: SelectHTMLAttributes<HTMLSelectElement>) {
    return <select className={cn(inputClass, className)} {...props} />;
}

export function Checkbox({
    label,
    description,
    ...props
}: InputHTMLAttributes<HTMLInputElement> & { label: string; description?: string }) {
    return (
        <label className="flex items-start gap-3 text-sm">
            <input
                type="checkbox"
                className="mt-0.5 size-4 rounded border-slate-300 text-slate-900 focus:ring-slate-400"
                {...props}
            />
            <span>
                <span className="font-medium text-slate-800">{label}</span>
                {description && <span className="block text-xs text-slate-500">{description}</span>}
            </span>
        </label>
    );
}

export function Card({
    title,
    children,
    className,
    actions,
}: {
    title?: string;
    children: ReactNode;
    className?: string;
    actions?: ReactNode;
}) {
    return (
        <section className={cn('rounded-lg border border-slate-200 bg-white shadow-sm', className)}>
            {(title || actions) && (
                <header className="flex items-center justify-between gap-4 border-b border-slate-200 px-5 py-3">
                    {title && <h2 className="text-sm font-semibold text-slate-800">{title}</h2>}
                    {actions}
                </header>
            )}
            <div className="p-5">{children}</div>
        </section>
    );
}

const badgeColors: Record<string, string> = {
    published: 'bg-emerald-100 text-emerald-800',
    approved: 'bg-emerald-100 text-emerald-800',
    scheduled: 'bg-sky-100 text-sky-800',
    pending: 'bg-amber-100 text-amber-800',
    draft: 'bg-slate-100 text-slate-700',
    trash: 'bg-red-100 text-red-800',
    spam: 'bg-red-100 text-red-800',
    administrator: 'bg-purple-100 text-purple-800',
    editor: 'bg-sky-100 text-sky-800',
    author: 'bg-emerald-100 text-emerald-800',
    contributor: 'bg-amber-100 text-amber-800',
    subscriber: 'bg-slate-100 text-slate-700',
    page: 'bg-indigo-100 text-indigo-800',
    post: 'bg-slate-100 text-slate-700',
};

type BadgeValue = PostStatus | CommentStatus | Role | PostKind;

const badgeLabels: Record<BadgeValue, MessageKey> = {
    published: 'status.published',
    approved: 'status.approved',
    scheduled: 'status.scheduled',
    pending: 'status.pending',
    draft: 'status.draft',
    trash: 'status.trash',
    spam: 'status.spam',
    administrator: 'roles.administrator',
    editor: 'roles.editor',
    author: 'roles.author',
    contributor: 'roles.contributor',
    subscriber: 'roles.subscriber',
    page: 'kinds.page',
    post: 'kinds.post',
};

export function Badge({ value, className }: { value: BadgeValue; className?: string }) {
    const { t } = useI18n();

    return (
        <span
            className={cn(
                'inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium',
                badgeColors[value] ?? 'bg-slate-100 text-slate-700',
                className,
            )}
        >
            {t(badgeLabels[value])}
        </span>
    );
}

export function EmptyState({ title, children }: { title: string; children?: ReactNode }) {
    return (
        <div className="rounded-lg border border-dashed border-slate-300 px-6 py-12 text-center">
            <p className="text-sm font-medium text-slate-700">{title}</p>
            {children && <div className="mt-2 text-sm text-slate-500">{children}</div>}
        </div>
    );
}

export function PageHeader({
    title,
    description,
    actions,
}: {
    title: string;
    description?: string;
    actions?: ReactNode;
}) {
    return (
        <div className="mb-6 flex flex-wrap items-start justify-between gap-4">
            <div>
                <h1 className="text-2xl font-semibold text-slate-900">{title}</h1>
                {description && <p className="mt-1 text-sm text-slate-500">{description}</p>}
            </div>
            {actions && <div className="flex flex-wrap items-center gap-2">{actions}</div>}
        </div>
    );
}

export function Modal({
    title,
    onClose,
    children,
    wide,
}: {
    title: string;
    onClose: () => void;
    children: ReactNode;
    wide?: boolean;
}) {
    const { t } = useI18n();

    return (
        <div
            className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 p-4"
            onClick={onClose}
            role="presentation"
        >
            <div
                role="dialog"
                aria-modal="true"
                aria-label={title}
                className={cn(
                    'flex max-h-[90vh] w-full flex-col rounded-lg bg-white shadow-xl',
                    wide ? 'max-w-5xl' : 'max-w-lg',
                )}
                onClick={(event) => event.stopPropagation()}
            >
                <header className="flex items-center justify-between border-b border-slate-200 px-5 py-3">
                    <h2 className="text-base font-semibold text-slate-900">{title}</h2>
                    <button
                        type="button"
                        onClick={onClose}
                        className="rounded p-1 text-slate-500 hover:bg-slate-100"
                        aria-label={t('common.close')}
                    >
                        <Icon name="close" />
                    </button>
                </header>
                <div className="overflow-y-auto p-5">{children}</div>
            </div>
        </div>
    );
}
