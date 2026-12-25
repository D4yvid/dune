<script lang="ts">
import '@xyflow/svelte/dist/style.css';
import {
  Background,
  BackgroundVariant,
  Controls,
  type Edge,
  MarkerType,
  type Node,
  SvelteFlow,
} from '@xyflow/svelte';
import type { StateMachine } from '../adapters/state-machines.ts';
import { unrollMachine } from './machine-layout.ts';
import { stateRole } from './machine-tone.ts';
import StateNode from './StateNode.svelte';

/** One machine as a flow: states laid out left to right, every move an arrow. Click a state to light its moves. */
let { machine, selected = $bindable('') }: { machine: StateMachine; selected?: string } = $props();

const nodeTypes = { state: StateNode };

// Writable deriveds: Svelte Flow moves nodes when dragged, and a new machine or selection lays them out again.
const tree = $derived(unrollMachine(machine));
let nodes = $derived<Node[]>(
  tree.nodes.map((p) => ({
    id: p.key,
    type: 'state',
    position: { x: p.x, y: p.y },
    data: {
      name: p.state,
      role: stateRole(machine, p.state),
      lit: p.state === selected,
      copy: p.copy,
      runs: machine.states.find((s) => s.name === p.state)?.runs ?? null,
    },
  })),
);
const stateOf = (key: string) => tree.nodes.find((p) => p.key === key)?.state ?? '';
let edges = $derived<Edge[]>(
  tree.links.map((l) => {
    const touched = stateOf(l.source) === selected || stateOf(l.target) === selected;

    return {
      id: l.key,
      source: l.source,
      target: l.target,
      type: 'smoothstep',
      label: l.label || undefined,
      class: selected ? (touched ? 'lit' : 'dim') : '',
      markerEnd: { type: MarkerType.ArrowClosed, width: 14, height: 14 },
      pathOptions: { borderRadius: 0 },
    };
  }),
);
</script>

<div class="flow">
  <SvelteFlow
    bind:nodes
    bind:edges
    {nodeTypes}
    forceColorMode="dark"
    fitView
    nodesConnectable={false}
    proOptions={{ hideAttribution: true }}
    onnodeclick={({ node }) => {
      const state = stateOf(node.id);
      selected = selected === state ? '' : state;
    }}
    onpaneclick={() => (selected = '')}
  >
    <Background variant={BackgroundVariant.Dots} gap={16} size={1} />
    <Controls showLock={false} />
  </SvelteFlow>
</div>

<style>
  .flow {
    width: 100%;
    height: 100%;
  }

  /* Svelte Flow in dune's palette: square, flat, no blur. */
  .flow :global(.svelte-flow) {
    --xy-background-color: var(--bg-rail);
    --xy-background-pattern-dots-color-default: var(--bg3);
    --xy-edge-stroke-default: var(--grey-dim);
    --xy-edge-stroke-selected-default: var(--purple);
    --xy-edge-stroke-width-default: 2;
    --xy-node-border-radius-default: 0;
    --xy-node-boxshadow-selected-default: none;
    --xy-node-boxshadow-hover-default: none;
    --xy-controls-button-background-color-default: var(--bg0);
    --xy-controls-button-background-color-hover-default: var(--bg1);
    --xy-controls-button-color-default: var(--fg);
    --xy-controls-button-border-color-default: var(--bg3);
    --xy-controls-box-shadow-default: none;

    font-family: var(--font-mono);
  }

  .flow :global(.svelte-flow__node-state) {
    padding: 0;
    border: 0;
    background: none;
  }

  .flow :global(.svelte-flow__edge.lit .svelte-flow__edge-path) {
    stroke: var(--purple);
  }

  .flow :global(.svelte-flow__edge.dim) {
    opacity: 0.25;
  }

  .flow :global(.svelte-flow__edge-label) {
    background: var(--bg0);
    color: var(--grey);
  }

  .flow :global(.svelte-flow__arrowhead polyline) {
    fill: var(--grey-dim);
    stroke: var(--grey-dim);
  }
</style>
