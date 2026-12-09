import { cn } from '@/lib/utils';

export default function DropLine({ className }: { className?: string }) {
    return (
        <span
            aria-hidden
            className={cn('pointer-events-none absolute inset-x-0 z-10 h-1 rounded bg-blue-500', className)}
        />
    );
}
