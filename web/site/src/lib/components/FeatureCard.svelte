<script lang="ts">
  import BookOpenIcon from "phosphor-svelte/lib/BookOpenIcon";
  import CalendarIcon from "phosphor-svelte/lib/CalendarIcon";
  import CodeIcon from "phosphor-svelte/lib/CodeIcon";
  import GraduationCapIcon from "phosphor-svelte/lib/GraduationCapIcon";
  import type { Feature } from "../content/features";

  let { feature }: { feature: Feature } = $props();

  const icons = {
    calendar: CalendarIcon,
    graduation: GraduationCapIcon,
    campus: BookOpenIcon,
    script: CodeIcon,
  } as const;

  const Icon = $derived(icons[feature.icon]);
</script>

<article class="card">
  <div class="card-head">
    <span class="icon" aria-hidden="true">
      <Icon size={20} />
    </span>
    <h3>{feature.title}</h3>
  </div>

  <p class="description">{feature.description}</p>

  <ul class="commands" aria-label={`${feature.title} 示例命令`}>
    {#each feature.commands as command (command)}
      <li>
        <span class="prompt" aria-hidden="true">$</span>
        <code>{command}</code>
      </li>
    {/each}
  </ul>
</article>

<style>
  .card {
    display: flex;
    flex-direction: column;
    height: 100%;
    padding: 1.35rem 1.45rem 1.45rem;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    transition: border-color var(--duration-fast) var(--ease-out);
  }

  .card:hover {
    border-color: var(--border-strong);
  }

  .card-head {
    display: flex;
    align-items: center;
    gap: 0.65rem;
    margin-bottom: 0.65rem;
  }

  .icon {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    color: var(--accent);
  }

  h3 {
    color: var(--text);
    font-size: 1.08rem;
    font-weight: 600;
    line-height: 1.4;
  }

  .description {
    color: var(--text-muted);
    font-size: 0.93rem;
    line-height: 1.75;
  }

  .commands {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    margin-top: auto;
    padding-top: 1.1rem;
    border-top: 1px solid var(--border);
  }

  .card .description {
    margin-bottom: 1.1rem;
  }

  .commands li {
    display: flex;
    align-items: baseline;
    gap: 0.5rem;
    min-width: 0;
    overflow-x: auto;
    color: var(--text);
    font-size: 0.82rem;
    line-height: 1.65;
    scrollbar-width: thin;
  }

  .prompt {
    color: var(--accent);
    user-select: none;
  }

  .commands code {
    white-space: nowrap;
  }
</style>
