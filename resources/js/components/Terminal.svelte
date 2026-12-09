<script lang="ts">
    import { onMount } from 'svelte';
    import { Terminal as XTerm } from '@xterm/xterm';
    import { FitAddon } from '@xterm/addon-fit';
    import { WebglAddon } from '@xterm/addon-webgl';
    import '@xterm/xterm/css/xterm.css';

    interface Props {
        /** The Window whose Terminal this is: it attaches to the same shell, across app restarts. */
        windowId: number;
        /** The focused Window's Terminal takes the keyboard. */
        isFocused: boolean;
    }

    let { windowId, isFocused }: Props = $props();
    let host: HTMLDivElement;
    let terminal: XTerm | undefined = $state.raw();

    $effect(() => {
        if (isFocused) terminal?.focus();
    });

    // The old app's tri-dark terminal colours (DESIGN.md). Bright colours other than black and white
    // are left to xterm, as the old app left them, so bold output looks the same.
    const theme = {
        background: '#0e0f12',
        foreground: '#d6d8de',
        cursor: '#d6d8de',
        selectionBackground: '#3a3f4b',
        black: '#15171c',
        red: '#f7768e',
        green: '#9ece6a',
        yellow: '#e0af68',
        blue: '#7aa2f7',
        magenta: '#bb9af7',
        cyan: '#7dcfff',
        white: '#d6d8de',
        brightBlack: '#7d828f',
        brightWhite: '#d6d8de',
    };

    onMount(() => {
        const xterm = new XTerm({
            fontFamily: '"Cascadia Mono", "JetBrains Mono", Menlo, Consolas, monospace',
            fontSize: 13,
            cursorBlink: false,
            scrollback: 5000,
            allowProposedApi: true,
            theme,
        });
        const fit = new FitAddon();
        xterm.loadAddon(fit);
        xterm.open(host);
        loadWebgl(xterm);
        fit.fit();

        const query = new URLSearchParams({ cols: `${xterm.cols}`, rows: `${xterm.rows}` });
        const socket = new WebSocket(
            `${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/api/windows/${windowId}/terminal?${query}`,
        );
        socket.binaryType = 'arraybuffer';
        const encoder = new TextEncoder();
        const isOpen = () => socket.readyState === WebSocket.OPEN;
        const sendSize = () => isOpen() && socket.send(JSON.stringify({ cols: xterm.cols, rows: xterm.rows }));

        socket.onopen = () => sendSize();
        socket.onmessage = (event) => {
            xterm.write(typeof event.data === 'string' ? event.data : new Uint8Array(event.data));
        };
        socket.onclose = () => xterm.write('\r\n\x1b[2m[process exited]\x1b[0m\r\n');

        const input = xterm.onData((data) => isOpen() && socket.send(encoder.encode(data)));
        const resize = xterm.onResize(sendSize);
        // A Window's frame animates over 220ms; refitting once it settles sends the shell one resize, not a dozen.
        let refit: ReturnType<typeof setTimeout> | undefined;
        const observer = new ResizeObserver(() => {
            clearTimeout(refit);
            refit = setTimeout(() => fit.fit(), 60);
        });
        observer.observe(host);
        terminal = xterm;

        return () => {
            terminal = undefined;
            observer.disconnect();
            clearTimeout(refit);
            input.dispose();
            resize.dispose();
            socket.close();
            xterm.dispose();
        };
    });

    function loadWebgl(xterm: XTerm) {
        try {
            xterm.loadAddon(new WebglAddon());
        } catch {
            // Without WebGL, xterm keeps its DOM renderer...
        }
    }
</script>

<div class="h-full w-full bg-background pt-1.5 pl-2">
    <div bind:this={host} class="h-full w-full"></div>
</div>
