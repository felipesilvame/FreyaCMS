import { Form, router } from '@inertiajs/react';
import { useState } from 'react';
import { Button, Card, Checkbox, EmptyState, Field, Input, PageHeader, Select } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import { capitalize, cn, newId } from '@/lib/utils';
import type { Category, Menu, MenuItem, MenuLocation } from '@/types';

interface PageOption {
    id: number;
    title: string;
    kind: 'post' | 'page';
    slug: string;
}

interface Props {
    menus: Menu[];
    pages: PageOption[];
    categories: Category[];
    locations: MenuLocation[];
}

interface DraftItem {
    key: string;
    parent_key: string | null;
    label: string;
    url: string;
    post_id: number | null;
    opens_in_new_tab: boolean;
}

function toDraft(items: MenuItem[]): DraftItem[] {
    const keys = new Map(items.map((item) => [item.id, `item-${item.id}`]));

    return items.map((item) => ({
        key: keys.get(item.id) ?? newId(),
        parent_key: item.parent_id ? (keys.get(item.parent_id) ?? null) : null,
        label: item.label,
        url: item.url ?? '',
        post_id: item.post_id,
        opens_in_new_tab: item.opens_in_new_tab,
    }));
}

/** Items are kept flat in display order; a child always follows its parent. */
function MenuBuilder({
    menu,
    pages,
    categories,
    locations,
}: {
    menu: Menu;
    pages: PageOption[];
    categories: Category[];
    locations: MenuLocation[];
}) {
    const [name, setName] = useState(menu.name);
    const [location, setLocation] = useState<string>(menu.location ?? '');
    const [items, setItems] = useState<DraftItem[]>(() => toDraft(menu.items ?? []));
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [saving, setSaving] = useState(false);
    const [pick, setPick] = useState('');

    const update = (key: string, patch: Partial<DraftItem>) =>
        setItems((list) => list.map((item) => (item.key === key ? { ...item, ...patch } : item)));

    const remove = (key: string) =>
        setItems((list) => list.filter((item) => item.key !== key && item.parent_key !== key));

    const move = (index: number, direction: -1 | 1) => {
        const target = index + direction;
        if (target < 0 || target >= items.length) return;
        const next = [...items];
        [next[index], next[target]] = [next[target], next[index]];
        setItems(next);
    };

    const indent = (index: number) => {
        const previous = items
            .slice(0, index)
            .reverse()
            .find((item) => item.parent_key === null);
        if (previous) update(items[index].key, { parent_key: previous.key });
    };

    const outdent = (key: string) => update(key, { parent_key: null });

    const addCustom = () =>
        setItems((list) => [
            ...list,
            { key: newId(), parent_key: null, label: 'New link', url: '/', post_id: null, opens_in_new_tab: false },
        ]);

    const addFromPick = () => {
        if (!pick) return;
        const [type, id] = pick.split(':');

        if (type === 'post') {
            const page = pages.find((item) => item.id === Number(id));
            if (page)
                setItems((list) => [
                    ...list,
                    {
                        key: newId(),
                        parent_key: null,
                        label: page.title,
                        url: '',
                        post_id: page.id,
                        opens_in_new_tab: false,
                    },
                ]);
        } else {
            const category = categories.find((item) => item.id === Number(id));
            if (category)
                setItems((list) => [
                    ...list,
                    {
                        key: newId(),
                        parent_key: null,
                        label: category.name,
                        url: `/category/${category.slug}`,
                        post_id: null,
                        opens_in_new_tab: false,
                    },
                ]);
        }

        setPick('');
    };

    const save = () => {
        setSaving(true);
        router.put(
            `/admin/menus/${menu.id}`,
            {
                name,
                location: location || null,
                items: items.map((item) => ({ ...item, url: item.post_id ? null : item.url || null })),
            },
            {
                preserveScroll: true,
                onError: (next) => setErrors(next),
                onSuccess: () => setErrors({}),
                onFinish: () => setSaving(false),
            },
        );
    };

    const destroy = () => {
        if (window.confirm(`Delete the menu "${menu.name}"?`)) {
            router.delete(`/admin/menus/${menu.id}`);
        }
    };

    return (
        <Card
            title={menu.name}
            actions={
                <Button variant="danger" onClick={destroy}>
                    Delete menu
                </Button>
            }
        >
            <div className="flex flex-col gap-5">
                <div className="grid gap-3 sm:grid-cols-2">
                    <Field label="Menu name" error={errors.name}>
                        <Input value={name} onChange={(event) => setName(event.target.value)} />
                    </Field>
                    <Field
                        label="Display location"
                        hint="Mobile falls back to the primary menu when empty."
                        error={errors.location}
                    >
                        <Select value={location} onChange={(event) => setLocation(event.target.value)}>
                            <option value="">Not displayed</option>
                            {locations.map((item) => (
                                <option key={item} value={item}>
                                    {capitalize(item)}
                                </option>
                            ))}
                        </Select>
                    </Field>
                </div>

                <div>
                    <h3 className="mb-2 text-sm font-medium text-slate-700">Menu items</h3>
                    {items.length === 0 && (
                        <p className="mb-2 text-sm text-slate-500">No items yet. Add pages or custom links below.</p>
                    )}
                    <ol className="flex flex-col gap-2">
                        {items.map((item, index) => {
                            const linked = item.post_id ? pages.find((page) => page.id === item.post_id) : undefined;
                            const prefix = `items.${index}.`;

                            return (
                                <li
                                    key={item.key}
                                    className={cn(
                                        'rounded-md border border-slate-200 bg-slate-50 p-3',
                                        item.parent_key && 'ml-8',
                                    )}
                                >
                                    <div className="grid gap-2 sm:grid-cols-[1fr_1fr_auto]">
                                        <Field label="Label" error={errors[`${prefix}label`]}>
                                            <Input
                                                value={item.label}
                                                onChange={(event) => update(item.key, { label: event.target.value })}
                                            />
                                        </Field>
                                        {linked ? (
                                            <Field label="Links to">
                                                <Input
                                                    value={`${capitalize(linked.kind)}: ${linked.title}`}
                                                    readOnly
                                                    className="bg-slate-100"
                                                />
                                            </Field>
                                        ) : (
                                            <Field label="URL" error={errors[`${prefix}url`]}>
                                                <Input
                                                    value={item.url}
                                                    onChange={(event) => update(item.key, { url: event.target.value })}
                                                    placeholder="/about or https://…"
                                                />
                                            </Field>
                                        )}
                                        <div className="flex items-end gap-1">
                                            <Button
                                                variant="ghost"
                                                className="px-2"
                                                aria-label="Move up"
                                                disabled={index === 0}
                                                onClick={() => move(index, -1)}
                                            >
                                                ↑
                                            </Button>
                                            <Button
                                                variant="ghost"
                                                className="px-2"
                                                aria-label="Move down"
                                                disabled={index === items.length - 1}
                                                onClick={() => move(index, 1)}
                                            >
                                                ↓
                                            </Button>
                                            {item.parent_key ? (
                                                <Button
                                                    variant="ghost"
                                                    className="px-2"
                                                    aria-label="Outdent"
                                                    onClick={() => outdent(item.key)}
                                                >
                                                    ←
                                                </Button>
                                            ) : (
                                                <Button
                                                    variant="ghost"
                                                    className="px-2"
                                                    aria-label="Make sub-item"
                                                    disabled={index === 0}
                                                    onClick={() => indent(index)}
                                                >
                                                    →
                                                </Button>
                                            )}
                                            <Button
                                                variant="ghost"
                                                className="px-2 text-red-600"
                                                aria-label="Remove"
                                                onClick={() => remove(item.key)}
                                            >
                                                ✕
                                            </Button>
                                        </div>
                                    </div>
                                    <div className="mt-2">
                                        <Checkbox
                                            label="Open in a new tab"
                                            checked={item.opens_in_new_tab}
                                            onChange={(event) =>
                                                update(item.key, { opens_in_new_tab: event.target.checked })
                                            }
                                        />
                                    </div>
                                </li>
                            );
                        })}
                    </ol>
                    {errors.items && <p className="mt-2 text-xs text-red-600">{errors.items}</p>}
                </div>

                <div className="flex flex-wrap items-end gap-2 border-t border-slate-100 pt-4">
                    <Field label="Add from your content" className="min-w-64">
                        <Select value={pick} onChange={(event) => setPick(event.target.value)}>
                            <option value="">Choose…</option>
                            <optgroup label="Pages">
                                {pages
                                    .filter((page) => page.kind === 'page')
                                    .map((page) => (
                                        <option key={page.id} value={`post:${page.id}`}>
                                            {page.title}
                                        </option>
                                    ))}
                            </optgroup>
                            <optgroup label="Posts">
                                {pages
                                    .filter((page) => page.kind === 'post')
                                    .map((page) => (
                                        <option key={page.id} value={`post:${page.id}`}>
                                            {page.title}
                                        </option>
                                    ))}
                            </optgroup>
                            <optgroup label="Categories">
                                {categories.map((category) => (
                                    <option key={category.id} value={`category:${category.id}`}>
                                        {category.name}
                                    </option>
                                ))}
                            </optgroup>
                        </Select>
                    </Field>
                    <Button variant="secondary" onClick={addFromPick} disabled={!pick}>
                        Add to menu
                    </Button>
                    <Button variant="secondary" onClick={addCustom}>
                        Add custom link
                    </Button>
                    <Button className="ml-auto" onClick={save} disabled={saving}>
                        {saving ? 'Saving…' : 'Save menu'}
                    </Button>
                </div>
            </div>
        </Card>
    );
}

export default function Index({ menus, pages, categories, locations }: Props) {
    return (
        <>
            <PageHeader
                title="Menus"
                description="Build the navigation shown in the header, the mobile drawer and the footer."
            />

            <div className="flex flex-col gap-6">
                {menus.length === 0 && (
                    <EmptyState title="No menus yet">
                        Create your first menu below and assign it to the primary location.
                    </EmptyState>
                )}

                {menus.map((menu) => (
                    <MenuBuilder
                        key={`${menu.id}-${menu.items?.length ?? 0}`}
                        menu={menu}
                        pages={pages}
                        categories={categories}
                        locations={locations}
                    />
                ))}

                <Card title="Create a menu">
                    <Form action="/admin/menus" method="post" resetOnSuccess className="flex flex-wrap items-end gap-3">
                        {({ errors, processing }) => (
                            <>
                                <Field label="Name" error={errors.name} className="min-w-56">
                                    <Input name="name" required placeholder="Main navigation" />
                                </Field>
                                <Field label="Location" error={errors.location}>
                                    <Select name="location" defaultValue="">
                                        <option value="">Not displayed</option>
                                        {locations.map((item) => (
                                            <option key={item} value={item}>
                                                {capitalize(item)}
                                            </option>
                                        ))}
                                    </Select>
                                </Field>
                                <Button type="submit" disabled={processing}>
                                    Create menu
                                </Button>
                            </>
                        )}
                    </Form>
                </Card>
            </div>
        </>
    );
}

Index.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
