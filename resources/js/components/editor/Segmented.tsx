import { cn } from '@/lib/utils';

export default function Segmented<T extends string>({
    label,
    value,
    onChange,
    options,
}: {
    label: string;
    value: T;
    onChange: (value: T) => void;
    options: { value: T; label: string }[];
}) {
    return (
        <div role="group" aria-label={label} className="flex rounded-md border border-slate-200 p-0.5 text-xs">
            {options.map((option) => (
                <button
                    key={option.value}
                    type="button"
                    aria-pressed={value === option.value}
                    onClick={() => onChange(option.value)}
                    className={cn(
                        'rounded px-2 py-1 font-medium',
                        value === option.value ? 'bg-slate-900 text-white' : 'text-slate-600 hover:bg-slate-100',
                    )}
                >
                    {option.label}
                </button>
            ))}
        </div>
    );
}
