import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/svelte';

// A terminal measures its cells once, as it opens: the bundled fonts load first, so it measures them...
await Promise.all([
    document.fonts.load('13px "JetBrains Mono Variable"'),
    document.fonts.load('13px "Inter Variable"'),
]).catch(() => undefined);

void createInertiaApp({
    progress: {
        color: '#7aa2f7',
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
