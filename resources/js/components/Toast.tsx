import { usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

export default function Toast() {
    const { flash } = usePage();
    const message = typeof flash.toast === 'string' ? flash.toast : null;
    const [visible, setVisible] = useState(false);

    useEffect(() => {
        if (!message) {
            return;
        }

        setVisible(true);
        const timer = window.setTimeout(() => setVisible(false), 4000);

        return () => window.clearTimeout(timer);
    }, [message]);

    if (!message || !visible) {
        return null;
    }

    return (
        <div
            role="status"
            className="fixed right-4 bottom-4 z-50 rounded-md bg-slate-900 px-4 py-3 text-sm text-white shadow-lg"
        >
            {message}
        </div>
    );
}
