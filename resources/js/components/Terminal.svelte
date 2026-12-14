<script lang="ts">
    import { onMount } from 'svelte';
    import { registerTerminal } from '@/lib/fileDrop';
    import { Terminal as XTerm } from '@xterm/xterm';
    import { FitAddon } from '@xterm/addon-fit';
    import { WebglAddon } from '@xterm/addon-webgl';
    import { isClosing } from '@/lib/closing';
    import { TERMINAL_FONT, fontStack } from '@/lib/theme';
    import '@xterm/xterm/css/xterm.css';

    interface Props {
        /** The Window whose Terminal this is: it attaches to the same shell, across app restarts. */
        windowId: number;
        /** The focused Window's Terminal takes the keyboard. */
        isFocused: boolean;
        /** Shows the Backdrop through the Terminal. WebGL can't, so it's left off while this is on. */
        transparent: boolean;
        /** The font the terminal draws in, or null for the default. */
        codeFont: string | null;
        /** Called when the shell ends; the Terminal says it exited when there is no handler. */
        onExit?: () => void;
    }

    let { windowId, isFocused, transparent, codeFont, onExit }: Props = $props();
    let host: HTMLDivElement;
    let terminal: XTerm | undefined = $state.raw();
    let webgl: WebglAddon | undefined;
    let fit: FitAddon | undefined;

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
            fontFamily: TERMINAL_FONT,
            fontSize: 13,
            cursorBlink: false,
            scrollback: 5000,
            allowProposedApi: true,
            theme,
        });
        fit = new FitAddon();
        xterm.loadAddon(fit);
        xterm.open(host);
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
        // A Window the user closes ends its shell on purpose: nothing is written into it.
        socket.onclose = () => {
            if (isClosing(windowId)) return;
            if (onExit) onExit();
            else xterm.write('\r\n\x1b[2m[process exited]\x1b[0m\r\n');
        };

        const input = xterm.onData((data) => isOpen() && socket.send(encoder.encode(data)));
        // A file dropped here types its path, as if typed: through the same input.
        const forget = registerTerminal(windowId, (text) => xterm.input(text, true));
        const resize = xterm.onResize(sendSize);
        // A Window's frame animates over 220ms; refitting once it settles sends the shell one resize, not a dozen.
        let refit: ReturnType<typeof setTimeout> | undefined;
        const observer = new ResizeObserver(() => {
            clearTimeout(refit);
            refit = setTimeout(() => fit?.fit(), 60);
        });
        observer.observe(host);
        terminal = xterm;

        return () => {
            terminal = undefined;
            observer.disconnect();
            clearTimeout(refit);
            forget();
            input.dispose();
            resize.dispose();
            socket.close();
            xterm.dispose();
        };
    });

    function loadWebgl(xterm: XTerm) {
        try {
            webgl = new WebglAddon();
            xterm.loadAddon(webgl);
        } catch {
            // Without WebGL, xterm keeps its DOM renderer...
        }
    }

    // Transparency: the background goes clear, and WebGL (which draws an opaque background) is
    // disposed so xterm falls back to its DOM renderer. Back to opaque, WebGL comes back.
    $effect(() => {
        if (!terminal) return;
        terminal.options.fontFamily = fontStack(codeFont, TERMINAL_FONT);
        // A new font is a new cell size: refit, so the shell's columns and rows match what is drawn.
        fit?.fit();
    });

    $effect(() => {
        const xterm = terminal;
        if (!xterm) return;
        xterm.options.allowTransparency = transparent;
        xterm.options.theme = { ...theme, background: transparent ? 'rgba(0, 0, 0, 0)' : theme.background };
        if (transparent) {
            webgl?.dispose();
            webgl = undefined;
        } else if (!webgl) {
            loadWebgl(xterm);
        }
    });
</script>

<div class="h-full w-full pt-1.5 pl-2" class:bg-background={!transparent}>
    <div bind:this={host} class="h-full w-full"></div>
</div>
