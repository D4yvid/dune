<script lang="ts">
import '@xyflow/svelte/dist/style.css';
import { Background, BackgroundVariant, type Edge, type Node, SvelteFlow } from '@xyflow/svelte';
import FlowControls from './FlowControls.svelte';
import type { StateMachine } from '../adapters/state-machines.ts';
import { TURN_AT, TURN_STEP, unrollMachine } from './machine-layout.ts';
import { stateRole } from './machine-tone.ts';
import PixelEdge from './PixelEdge.svelte';
import StateNode from './StateNode.svelte';

/** One machine as a flow: states laid out left to right, every move an arrow. Click a state to light its moves. */
let { machine, selected = $bindable('') }: { machine: StateMachine; selected?: string } = $props();

const nodeTypes = { state: StateNode };
const edgeTypes = { pixel: PixelEdge };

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
const yOf = (key: string) => tree.nodes.find((p) => p.key === key)?.y ?? 0;
const PALETTE = ['aqua', 'blue', 'purple', 'orange', 'yellow', 'green', 'red'];
const SPREAD = 8;

/** Siblings leave their state at their own height, in target order, and the farthest turns first: no two lines merge. */
function routes(links: typeof tree.links) {
  const out = new Map<string, { exit: number; turn: number }>();
  const bySource = Map.groupBy(links, (l) => l.source);
  for (const [source, group] of bySource) {
    const sorted = group.toSorted((a, b) => yOf(a.target) - yOf(b.target));
    const far = group.toSorted(
      (a, b) => Math.abs(yOf(b.target) - yOf(source)) - Math.abs(yOf(a.target) - yOf(source)),
    );

    const n = group.length;
    for (const l of group) {
      const rank = far.indexOf(l);
      out.set(l.key, {
        exit: (sorted.indexOf(l) - (n - 1) / 2) * SPREAD,
        turn: TURN_AT + TURN_STEP * rank,
      });
    }
  }

  return out;
}

const routed = $derived(routes(tree.links));
let edges = $derived<Edge[]>(
  tree.links.map((l, i) => {
    const touched = stateOf(l.source) === selected || stateOf(l.target) === selected;
    const route = routed.get(l.key) ?? { exit: 0, turn: TURN_AT };

    return {
      id: l.key,
      source: l.source,
      target: l.target,
      type: 'pixel',
      data: { color: PALETTE[i % PALETTE.length] ?? 'grey', clauses: l.clauses, ...route },
      class: selected ? (touched ? 'lit' : 'dim') : '',
    };
  }),
);
</script>

<div class="flow">
  <SvelteFlow
    bind:nodes
    bind:edges
    {nodeTypes}
    {edgeTypes}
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
    <FlowControls />
  </SvelteFlow>
</div>

<style>
  /* The library caps its own icons at 12px; dune's pixel icons keep their grid size. */
  .flow :global(.svelte-flow__controls-button svg) {
    width: auto;
    max-width: none;
    max-height: none;
  }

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

  /* On the last leg of its line, which no other line shares; above the boxes. */
  .flow :global(.pixel-edge-label) {
    z-index: 1001;
    display: flex;
    align-items: center;
    white-space: nowrap;
    padding: 0 var(--space-2);
    border: 1px solid var(--edge);
    background: var(--bg0);
    color: var(--edge);
    font-family: var(--font-mono);
  }

  .flow :global(.svelte-flow__edge.lit .svelte-flow__edge-path) {
    stroke-width: 4;
  }

  .flow :global(.svelte-flow__edge.dim) {
    opacity: 0.25;
  }
</style>
