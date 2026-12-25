<script lang="ts">
import { ControlButton, Controls, useSvelteFlow } from '@xyflow/svelte';
import Icon from '../components/Icon.svelte';

/** Svelte Flow's zoom controls with dune's pixel icons in place of the library's SVGs. */
const flow = useSvelteFlow();
</script>

<Controls showZoom={false} showFitView={false} showLock={false}>
  <ControlButton onclick={() => flow.zoomIn()} title="Zoom in" aria-label="Zoom in"><Icon name="zoom-in" /></ControlButton>
  <ControlButton onclick={() => flow.zoomOut()} title="Zoom out" aria-label="Zoom out"><Icon name="zoom-out" /></ControlButton>
  <ControlButton onclick={() => flow.fitView()} title="Fit the view" aria-label="Fit the view"><Icon name="scale" /></ControlButton>
</Controls>
