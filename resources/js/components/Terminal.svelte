<script lang="ts">
    import { onMount } from 'svelte';
    import { Terminal } from '@xterm/xterm';
    import { FitAddon } from '@xterm/addon-fit';
    import { WebglAddon } from '@xterm/addon-webgl';
    import '@xterm/xterm/css/xterm.css';

    interface Props {
        /** The Project whose Terminal this is: it attaches to the same shell, across app restarts. */
        project: number;
    }

    let { project }: Props = $props();
    let host: HTMLDivElement;

    onMount(() => {
        const terminal = new Terminal({
            cursorBlink: true,
            fontFamily: "'SF Mono', Menlo, monospace",
            fontSize: 13,
            theme: { background: '#0d0f12' },
        });
        const fit = new FitAddon();
        terminal.loadAddon(fit);
        terminal.open(host);
        loadWebgl(terminal);
        fit.fit();

        const query = new URLSearchParams({ cols: `${terminal.cols}`, rows: `${terminal.rows}` });
        const socket = new WebSocket(
            `${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/api/projects/${project}/terminal?${query}`,
        );
        socket.binaryType = 'arraybuffer';
        const encoder = new TextEncoder();
        const isOpen = () => socket.readyState === WebSocket.OPEN;
        const sendSize = () => isOpen() && socket.send(JSON.stringify({ cols: terminal.cols, rows: terminal.rows }));

        socket.onopen = () => {
            sendSize();
            terminal.focus();
        };
        socket.onmessage = (event) => {
            terminal.write(typeof event.data === 'string' ? event.data : new Uint8Array(event.data));
        };
        socket.onclose = () => terminal.write('\r\n\x1b[2m[process exited]\x1b[0m\r\n');

        const input = terminal.onData((data) => isOpen() && socket.send(encoder.encode(data)));
        const resize = terminal.onResize(sendSize);
        const observer = new ResizeObserver(() => fit.fit());
        observer.observe(host);

        return () => {
            observer.disconnect();
            input.dispose();
            resize.dispose();
            socket.close();
            terminal.dispose();
        };
    });

    function loadWebgl(terminal: Terminal) {
        try {
            terminal.loadAddon(new WebglAddon());
        } catch {
            // Without WebGL, xterm keeps its DOM renderer...
        }
    }
</script>

<div bind:this={host} class="h-full w-full"></div>
