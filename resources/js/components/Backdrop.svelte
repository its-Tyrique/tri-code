<script lang="ts">
    import { backdropCss } from '@/lib/backdrop';

    interface Props {
        /** The Backdrop preset id. */
        background: string;
        /** The Project's colour, which the preset is drawn from. */
        accent: string;
        /** How far the canvas colour covers the Backdrop, 0 to `appearance.percentMax`. */
        dim: number;
    }

    let { background, accent, dim }: Props = $props();
</script>

<!-- Behind the Windows, which come after it in the Canvas. The Dim is the canvas colour laid over it. -->
<div class="pointer-events-none absolute inset-0" style:background={backdropCss(background, accent)} aria-hidden="true">
    <div class="absolute inset-0 bg-canvas" style:opacity={dim / 100}></div>
</div>
