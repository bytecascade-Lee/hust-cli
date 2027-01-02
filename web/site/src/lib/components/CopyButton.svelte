<script lang="ts">
  import { onDestroy } from "svelte";
  import CheckIcon from "phosphor-svelte/lib/CheckIcon";
  import CopyIcon from "phosphor-svelte/lib/CopyIcon";
  import XIcon from "phosphor-svelte/lib/XIcon";

  interface Props {
    text: string;
    label?: string;
    tone?: "light" | "dark";
  }

  let { text, label = "复制命令", tone = "light" }: Props = $props();

  let status = $state<"idle" | "copied" | "error">("idle");
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      status = "copied";
    } catch {
      status = "error";
    }

    if (timer) clearTimeout(timer);
    timer = setTimeout(() => {
      status = "idle";
    }, 2000);
  }

  onDestroy(() => {
    if (timer) clearTimeout(timer);
  });
</script>

<span class="copy-wrap">
  <button
    type="button"
    class="copy {tone} {status}"
    aria-label="{label}：{text}"
    title={status === "copied"
      ? "已复制"
      : status === "error"
        ? "复制失败"
        : label}
    onclick={copy}
  >
    {#if status === "copied"}
      <CheckIcon size={16} weight="bold" aria-hidden="true" />
    {:else if status === "error"}
      <XIcon size={16} weight="bold" aria-hidden="true" />
    {:else}
      <CopyIcon size={16} aria-hidden="true" />
    {/if}
  </button>
  <span class="visually-hidden" aria-live="polite">
    {status === "copied" ? "已复制" : status === "error" ? "复制失败" : ""}
  </span>
</span>

<style>
  .copy-wrap {
    display: inline-flex;
    flex: none;
  }

  .copy {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    padding: 0;
    color: var(--text-muted);
    background: transparent;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    transition:
      color var(--duration-fast) var(--ease-out),
      background-color var(--duration-fast) var(--ease-out);
  }

  .copy:hover {
    color: var(--text);
    background: var(--bg-muted);
  }

  .copy.dark {
    color: var(--terminal-muted);
  }

  .copy.dark:hover {
    color: var(--terminal-text);
    background: rgb(255 255 255 / 7%);
  }

  .copy.copied {
    color: var(--success);
  }

  .copy.dark.copied {
    color: var(--terminal-success);
  }

  .copy.error {
    color: var(--error);
  }

  .copy.dark.error {
    color: var(--terminal-error);
  }
</style>
