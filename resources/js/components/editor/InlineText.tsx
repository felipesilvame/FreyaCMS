import { type KeyboardEvent, useEffect, useRef } from 'react';
import { cn } from '@/lib/utils';

/**
 * A single line of text edited in place on the canvas. Like the rich text field it stays uncontrolled while focused,
 * so the caret never jumps. `rich` keeps inline markup (bold, links) for fields the server stores as HTML.
 */
export default function InlineText({
    value,
    onChange,
    placeholder,
    rich = false,
    className,
    onEnter,
    onBackspaceEmpty,
    focusOnMount = false,
}: {
    value: string;
    onChange: (value: string) => void;
    placeholder?: string;
    rich?: boolean;
    className?: string;
    onEnter?: () => void;
    onBackspaceEmpty?: () => void;
    focusOnMount?: boolean;
}) {
    const ref = useRef<HTMLSpanElement>(null);

    useEffect(() => {
        const element = ref.current;
        if (!element || element === document.activeElement) return;

        if (rich) {
            if (element.innerHTML !== value) element.innerHTML = value;
        } else if (element.textContent !== value) {
            element.textContent = value;
        }
    }, [value, rich]);

    useEffect(() => {
        if (focusOnMount) ref.current?.focus();
    }, [focusOnMount]);

    const read = (element: HTMLElement) => (rich ? element.innerHTML : (element.textContent ?? ''));

    const keyDown = (event: KeyboardEvent<HTMLSpanElement>) => {
        if (event.key === 'Enter') {
            event.preventDefault();
            onEnter?.();
        }

        if (event.key === 'Backspace' && onBackspaceEmpty && !event.currentTarget.textContent) {
            event.preventDefault();
            onBackspaceEmpty();
        }
    };

    return (
        <span
            ref={ref}
            contentEditable={rich ? true : 'plaintext-only'}
            suppressContentEditableWarning
            role="textbox"
            data-placeholder={placeholder}
            onInput={(event) => onChange(read(event.currentTarget))}
            onBlur={(event) => onChange(read(event.currentTarget))}
            onKeyDown={keyDown}
            onPaste={(event) => {
                if (!rich) return;
                event.preventDefault();
                document.execCommand('insertText', false, event.clipboardData.getData('text/plain'));
            }}
            className={cn('block min-w-[1ch] outline-none', className)}
        />
    );
}
