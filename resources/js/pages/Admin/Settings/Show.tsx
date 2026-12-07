import { useForm, usePage } from '@inertiajs/react';
import { Button, Card, Checkbox, Field, Input, PageHeader, Select } from '@/components/ui';
import AdminLayout from '@/layouts/AdminLayout';
import type { PostStatus, SharedProps } from '@/types';

interface Props {
    pages: { id: number; title: string; status: PostStatus }[];
}

export default function Show({ pages }: Props) {
    const { site } = usePage<SharedProps>().props;

    const form = useForm({
        site_title: site.site_title,
        tagline: site.tagline,
        posts_per_page: site.posts_per_page,
        comments_enabled: site.comments_enabled,
        comment_moderation: site.comment_moderation,
        allow_guest_comments: site.allow_guest_comments,
        registration_enabled: site.registration_enabled,
        show_author: site.show_author,
        front_page_id: site.front_page_id,
    });

    const { data, setData, errors, processing } = form;

    const submit = (event: React.FormEvent) => {
        event.preventDefault();
        form.transform((values) => ({ ...values, tagline: values.tagline || null }));
        form.put('/admin/settings', { preserveScroll: true });
    };

    return (
        <form onSubmit={submit} className="flex max-w-3xl flex-col gap-6">
            <PageHeader title="Settings" description="General options for the whole site." />

            <Card title="General">
                <div className="flex flex-col gap-4">
                    <Field label="Site title" error={errors.site_title}>
                        <Input
                            value={data.site_title}
                            onChange={(event) => setData('site_title', event.target.value)}
                            required
                        />
                    </Field>
                    <Field label="Tagline" hint="A few words describing the site." error={errors.tagline}>
                        <Input value={data.tagline} onChange={(event) => setData('tagline', event.target.value)} />
                    </Field>
                    <Checkbox
                        label="Show author names on posts"
                        checked={data.show_author}
                        onChange={(event) => setData('show_author', event.target.checked)}
                    />
                </div>
            </Card>

            <Card title="Reading">
                <div className="flex flex-col gap-4">
                    <Field
                        label="Front page"
                        hint="Show a static page instead of the latest posts."
                        error={errors.front_page_id}
                    >
                        <Select
                            value={data.front_page_id ?? ''}
                            onChange={(event) =>
                                setData('front_page_id', event.target.value ? Number(event.target.value) : null)
                            }
                        >
                            <option value="">Latest posts</option>
                            {pages.map((page) => (
                                <option key={page.id} value={page.id}>
                                    {page.title}
                                    {page.status !== 'published' ? ` (${page.status})` : ''}
                                </option>
                            ))}
                        </Select>
                    </Field>
                    <Field label="Posts per page" error={errors.posts_per_page}>
                        <Input
                            type="number"
                            min={1}
                            max={50}
                            value={data.posts_per_page}
                            onChange={(event) => setData('posts_per_page', Number(event.target.value))}
                            className="w-32"
                        />
                    </Field>
                </div>
            </Card>

            <Card title="Discussion">
                <div className="flex flex-col gap-4">
                    <Checkbox
                        label="Enable comments"
                        description="Comments are off by default. Turn them on to let readers discuss posts."
                        checked={data.comments_enabled}
                        onChange={(event) => setData('comments_enabled', event.target.checked)}
                    />
                    <Checkbox
                        label="Hold comments for moderation"
                        description="New comments wait for an editor's approval before they appear."
                        checked={data.comment_moderation}
                        disabled={!data.comments_enabled}
                        onChange={(event) => setData('comment_moderation', event.target.checked)}
                    />
                    <Checkbox
                        label="Allow comments from visitors who are not signed in"
                        checked={data.allow_guest_comments}
                        disabled={!data.comments_enabled}
                        onChange={(event) => setData('allow_guest_comments', event.target.checked)}
                    />
                </div>
            </Card>

            <Card title="Membership">
                <Checkbox
                    label="Anyone can register"
                    description="New accounts start as subscribers."
                    checked={data.registration_enabled}
                    onChange={(event) => setData('registration_enabled', event.target.checked)}
                />
            </Card>

            <div>
                <Button type="submit" disabled={processing}>
                    {processing ? 'Saving…' : 'Save settings'}
                </Button>
            </div>
        </form>
    );
}

Show.layout = (page: React.ReactNode) => <AdminLayout>{page}</AdminLayout>;
