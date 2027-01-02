<script lang="ts">
  import AppleLogoIcon from "phosphor-svelte/lib/AppleLogoIcon";
  import LinuxLogoIcon from "phosphor-svelte/lib/LinuxLogoIcon";
  import WindowsLogoIcon from "phosphor-svelte/lib/WindowsLogoIcon";
  import type { Platform } from "../content/platforms";

  let { platforms }: { platforms: readonly Platform[] } = $props();
</script>

<ul class="matrix" aria-label="支持的操作系统与架构">
  {#each platforms as platform (platform.name)}
    <li class="platform">
      <span class="platform-name">
        <span class="icon" aria-hidden="true">
          {#if platform.icon === "windows"}
            <WindowsLogoIcon size={18} />
          {:else if platform.icon === "apple"}
            <AppleLogoIcon size={18} />
          {:else}
            <LinuxLogoIcon size={18} />
          {/if}
        </span>
        {platform.name}
      </span>
      <span class="archs">
        {#each platform.architectures as arch (arch)}
          <span class="arch">{arch}</span>
        {/each}
      </span>
    </li>
  {/each}
</ul>

<style>
  .matrix {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 1rem;
  }

  .platform {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
    min-width: 0;
  }

  .platform-name {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    color: var(--text);
    font-size: 0.9rem;
    font-weight: 600;
    line-height: 1.4;
  }

  .icon {
    display: inline-flex;
    flex: none;
    color: var(--text-muted);
  }

  .archs {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
  }

  .arch {
    padding: 0.08rem 0.4rem;
    color: var(--text-muted);
    font-family: var(--font-mono);
    font-size: 0.72rem;
    line-height: 1.5;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 4px;
  }

  @media (max-width: 560px) {
    .matrix {
      grid-template-columns: 1fr;
      gap: 0.65rem;
    }

    .platform {
      flex-direction: row;
      align-items: center;
      justify-content: space-between;
      gap: 1rem;
    }
  }
</style>
