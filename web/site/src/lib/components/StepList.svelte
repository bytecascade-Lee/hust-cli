<script lang="ts">
  import CopyButton from "./CopyButton.svelte";
  import type { Step } from "../content/site";

  let { steps }: { steps: readonly Step[] } = $props();

  function segments(description: string) {
    return description
      .split(/(`[^`]+`)/g)
      .filter((part) => part.length > 0)
      .map((part) =>
        part.startsWith("`") && part.endsWith("`") && part.length > 2
          ? { kind: "code" as const, value: part.slice(1, -1) }
          : { kind: "text" as const, value: part },
      );
  }
</script>

<ol class="steps">
  {#each steps as step, index (step.title)}
    <li class="step">
      <span class="index" aria-hidden="true">
        {String(index + 1).padStart(2, "0")}
      </span>
      <div class="content">
        <h3>{step.title}</h3>
        <p>
          {#each segments(step.description) as segment, index (index)}
            {#if segment.kind === "code"}
              <code>{segment.value}</code>
            {:else}
              {segment.value}
            {/if}
          {/each}
        </p>
        {#if step.command}
          <div class="command-row">
            <code>{step.command}</code>
            <CopyButton text={step.command} label="复制命令" />
          </div>
        {/if}
      </div>
    </li>
  {/each}
</ol>

<style>
  .steps {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: clamp(1rem, 2.5vw, 1.5rem);
  }

  .step {
    display: flex;
    flex-direction: column;
    gap: 0.55rem;
    min-width: 0;
    padding-top: 1rem;
    border-top: 1px solid var(--border-strong);
  }

  .index {
    color: var(--accent);
    font-family: var(--font-mono);
    font-size: 0.78rem;
    letter-spacing: 0.05em;
  }

  .content {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    height: 100%;
  }

  h3 {
    color: var(--text);
    font-size: 1.02rem;
    font-weight: 600;
    line-height: 1.4;
  }

  p {
    color: var(--text-muted);
    font-size: 0.9rem;
    line-height: 1.75;
    text-wrap: pretty;
  }

  p code {
    padding: 0.08em 0.28em;
    color: var(--text);
    font-size: 0.86em;
    white-space: nowrap;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 4px;
  }

  .command-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    min-width: 0;
    margin-top: auto;
    padding: 0.32rem 0.32rem 0.32rem 0.65rem;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
  }

  .command-row code {
    min-width: 0;
    overflow-x: auto;
    color: var(--text);
    font-size: 0.78rem;
    white-space: nowrap;
    scrollbar-width: thin;
  }

  @media (max-width: 900px) {
    .steps {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  @media (max-width: 560px) {
    .steps {
      grid-template-columns: 1fr;
    }
  }
</style>
