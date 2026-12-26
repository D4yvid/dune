<script lang="ts">
import { onMount } from 'svelte';
import { goto } from '$app/navigation';
import { auth, setup } from '#lib/adapters/index.ts';
import type { OnboardingState } from '#lib/adapters/setup.ts';
import Logo from '#lib/components/Logo.svelte';
import StepFooter from '#lib/components/StepFooter.svelte';
import { axisTransition } from '#lib/navigation/motion.ts';
import { agents, languagePresets, languages, toolPresets, tools } from '#lib/onboarding/catalog.ts';
import { slide } from '#lib/onboarding/slide.ts';
import AgentsStep from '#lib/onboarding/steps/AgentsStep.svelte';
import ChoiceStep from '#lib/onboarding/steps/ChoiceStep.svelte';
import DoneStep from '#lib/onboarding/steps/DoneStep.svelte';
import type { Install } from '#lib/onboarding/steps/install.ts';

const STEPS = [
  {
    title: 'Which agents do you use?',
    hint: 'Install the agents dune will run. You can add more later.',
  },
  { title: 'Which tools do you use?', hint: 'Agents get these tools where they run.' },
  { title: 'Which languages do you use?', hint: 'Each brings its toolchain and language server.' },
  { title: "You're set", hint: 'This is what dune sets up for your agents.' },
];

let flow = $state<OnboardingState | null>(null);
let installs = $state<Record<string, Install>>({});
/** Which way the last step change went, for the slide. */
let travel = $state<1 | -1>(1);
/** Set by a step change, so only the new step's title takes focus (not the first load). */
let moved = false;

/** Moves focus to a step's title after a step change, so screen readers announce it. */
function announce(node: HTMLElement) {
  if (moved) node.focus({ preventScroll: true });
}

onMount(() => {
  if (!auth.signedIn()) {
    void goto('/login', { replaceState: true });

    return;
  }

  const saved = setup.state();

  if (saved.done) {
    void goto('/', { replaceState: true });

    return;
  }

  installs = Object.fromEntries(
    saved.installed.map((id) => [id, { status: 'installed', progress: 100 }]),
  );

  flow = saved;

  // Installs that were running when the page went away start again.
  for (const id of saved.installing) void install(id);
});

function update(patch: Partial<OnboardingState>) {
  if (!flow) return;

  // Installs are written by the adapter; everything else is this page's.
  flow = {
    ...flow,
    ...patch,
    installed: setup.state().installed,
    installing: setup.state().installing,
  };

  setup.save(flow);
}

function go(step: number) {
  moved = true;
  travel = step < (flow?.step ?? 0) ? -1 : 1;
  update({ step: Math.max(0, Math.min(STEPS.length - 1, step)) });
}

async function install(id: string) {
  installs[id] = { status: 'installing', progress: 0 };
  const result = await setup.install(id, (progress) => {
    installs[id] = { status: 'installing', progress };
  });

  installs[id] = {
    status: result,
    progress: result === 'installed' ? 100 : (installs[id]?.progress ?? 0),
  };

  if (flow) flow = { ...flow, installed: setup.state().installed };
}

async function finish() {
  update({ done: true });
  await goto('/', { replaceState: true });
}

const pick = (list: typeof tools, ids: string[]) => list.filter((item) => ids.includes(item.id));
</script>

<svelte:head><title>Set up · dune</title></svelte:head>

{#if flow}
  <div class="page">
    <header class="head">
      <Logo size={24} />
      <span class="brand">Set up dune</span>
    </header>
    <main class="stage">
      {#key flow.step}
        <div
          class="body"
          data-align={flow.step === 0 || flow.step === 3 ? 'center' : 'start'}
          in:axisTransition={slide(travel, 'in')}
          out:axisTransition={slide(travel, 'out')}
        >
          <h1 class="title" tabindex="-1" {@attach announce}>{STEPS[flow.step]?.title}</h1>
          <p class="hint">{STEPS[flow.step]?.hint}</p>
          {#if flow.step === 0}
            <AgentsStep items={agents} {installs} oninstall={install} />
          {:else if flow.step === 1}
            <ChoiceStep
              noun="tools"
              items={tools}
              presets={toolPresets}
              selected={flow.tools}
              onchange={(selected) => update({ tools: selected })}
            />
          {:else if flow.step === 2}
            <ChoiceStep
              noun="languages"
              items={languages}
              presets={languagePresets}
              selected={flow.languages}
              onchange={(selected) => update({ languages: selected })}
            />
          {:else}
            <DoneStep
              agents={pick(agents, flow.installed)}
              tools={pick(tools, flow.tools)}
              languages={pick(languages, flow.languages)}
              onback={() => go(2)}
              onfinish={finish}
            />
          {/if}
        </div>
      {/key}
    </main>
    {#if flow.step < 3}
      <StepFooter
        step={flow.step}
        total={3}
        onback={() => go((flow?.step ?? 1) - 1)}
        onskip={() => go((flow?.step ?? 0) + 1)}
        oncontinue={() => go((flow?.step ?? 0) + 1)}
      />
    {/if}
  </div>
{/if}

<style>
  /* The page is exactly the screen: header and footer stay, the step scrolls inside. */
  .page {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    position: fixed;
    top: 0;
    right: 0;
    left: 0;
    height: var(--pwa-app-h, 100%);
    overflow: hidden;
    background: var(--bg-dim);
  }

  .head {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    /* Its own height plus the status bar's, so the row is never under it. */
    height: calc(var(--head-h) + var(--pwa-safe-top, 0px));
    padding: 0 var(--space-7);
    padding-top: var(--pwa-safe-top, 0px);
    border-bottom: 1px solid var(--bg3);
  }

  .brand {
    color: var(--fg-bright);
  }

  /* Steps slide in and out over each other here. */
  .stage {
    display: grid;
    grid-template: minmax(0, 1fr) / minmax(0, 1fr);
    min-height: 0;
    overflow: hidden;
  }

  .stage > .body {
    grid-area: 1 / 1;
  }

  /* Each step is its own scroll context; list steps scroll only their list. */
  .body {
    display: flex;
    flex-direction: column;
    width: min(100%, 960px);
    min-height: 0;
    margin: 0 auto;
    padding: var(--space-7);
    overflow-y: auto;
  }

  /* The agents step: a few cards, centered in the page. */
  .body[data-align='center'] {
    align-items: center;
    justify-content: center;
    text-align: center;
  }

  .hint {
    margin: var(--space-2) 0 var(--space-7);
    color: var(--grey);
  }

  .title:focus {
    outline: none;
  }

  .title {
    color: var(--fg-bright);
  }
</style>
