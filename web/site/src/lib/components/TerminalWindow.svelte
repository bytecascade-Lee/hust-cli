<script lang="ts">
  import CopyButton from "./CopyButton.svelte";
  import type { TerminalBlock } from "../content/terminal";

  interface Props {
    blocks: readonly TerminalBlock[];
    logo?: readonly string[];
    name?: string;
    caption?: string;
  }

  let {
    blocks,
    logo,
    name = "hust-cli",
    caption = "示例输出",
  }: Props = $props();
</script>

<div class="terminal" role="group" aria-label="终端示例">
  <div class="titlebar">
    <span class="title-left">
      <span class="dot" aria-hidden="true"></span>
      <span>{name}</span>
    </span>
    <span class="caption">{caption}</span>
  </div>

  <div class="body">
    {#if logo && logo.length > 0}
      <pre class="logo" aria-hidden="true">{logo.join("\n")}</pre>
    {/if}

    {#each blocks as block (block.command)}
      <div class="block">
        <div class="command-row">
          <div class="command">
            <span class="prompt" aria-hidden="true">$</span>
            <code>{block.command}</code>
          </div>
          <CopyButton text={block.command} label="复制命令" tone="dark" />
        </div>

        <!-- 横向滚动区域需要可键盘聚焦 -->
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <pre
          class="output"
          role="region"
          tabindex="0"
          aria-label={`${block.command} 的示例输出`}><code
            >{#each block.lines as line, lineIndex (lineIndex)}<span
                class="line {line.tone ?? ''}">{line.text}</span
              >{/each}</code
          ></pre>
      </div>
    {/each}
  </div>
</div>

<style>
  .terminal {
    overflow: hidden;
    color: var(--terminal-text);
    font-family: var(--font-mono);
    background: var(--terminal-bg);
    border: 1px solid var(--terminal-border);
    border-radius: var(--radius-lg);
  }

  .titlebar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.7rem 1.1rem;
    color: var(--terminal-muted);
    font-size: 0.74rem;
    letter-spacing: 0.02em;
    background: var(--terminal-surface);
    border-bottom: 1px solid var(--terminal-border);
  }

  .title-left {
    display: inline-flex;
    align-items: center;
    gap: 0.55rem;
    color: var(--terminal-text);
  }

  .dot {
    width: 8px;
    height: 8px;
    flex: none;
    border-radius: 2px;
    background: var(--terminal-prompt);
  }

  .caption {
    color: var(--terminal-muted);
    font-size: 0.7rem;
  }

  .body {
    padding: 1.1rem 1.2rem 1.3rem;
  }

  .logo {
    margin: 0 0 1.15rem;
    overflow: hidden;
    color: var(--terminal-muted);
    font-size: 10px;
    line-height: 1.15;
    letter-spacing: 0;
    white-space: pre;
    opacity: 0.52;
    user-select: none;
  }

  .block + .block {
    margin-top: 1.15rem;
  }

  .command-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
  }

  .command {
    display: flex;
    align-items: baseline;
    gap: 0.55rem;
    min-width: 0;
    overflow-x: auto;
    font-size: 0.86rem;
    line-height: 1.6;
    scrollbar-width: thin;
  }

  .prompt {
    color: var(--terminal-prompt);
    user-select: none;
  }

  .command code {
    color: var(--terminal-text);
    white-space: nowrap;
  }

  .output {
    margin-top: 0.65rem;
    overflow-x: auto;
    font-size: 0.8rem;
    line-height: 1.75;
    color: var(--terminal-text);
    font-variant-ligatures: none;
    tab-size: 2;
    scrollbar-width: thin;
  }

  .output code {
    display: block;
  }

  .output:focus-visible {
    outline: 2px solid var(--terminal-prompt);
    outline-offset: 4px;
  }

  .line {
    display: block;
    min-width: max-content;
    white-space: pre;
  }

  .line.title {
    color: var(--terminal-title);
  }

  .line.head {
    color: var(--terminal-muted);
  }

  .line.rule {
    color: var(--terminal-rule);
  }

  .line.muted {
    color: var(--terminal-muted);
  }

  @media (max-width: 720px) {
    .logo {
      display: none;
    }
  }

  @media (max-width: 420px) {
    .body {
      padding: 0.95rem 0.9rem 1.1rem;
    }

    .output {
      font-size: 0.76rem;
    }
  }
</style>
