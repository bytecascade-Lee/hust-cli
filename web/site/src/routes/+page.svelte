<script lang="ts">
  import ArrowUpRightIcon from "phosphor-svelte/lib/ArrowUpRightIcon";
  import ButtonLink from "../lib/components/ButtonLink.svelte";
  import FaqList from "../lib/components/FaqList.svelte";
  import FeatureCard from "../lib/components/FeatureCard.svelte";
  import ResourceLink from "../lib/components/ResourceLink.svelte";
  import SectionHeading from "../lib/components/SectionHeading.svelte";
  import StepList from "../lib/components/StepList.svelte";
  import SupportMatrix from "../lib/components/SupportMatrix.svelte";
  import TerminalWindow from "../lib/components/TerminalWindow.svelte";
  import { asciiLogo, brand, links } from "../lib/content/brand";
  import { faq } from "../lib/content/faq";
  import { features } from "../lib/content/features";
  import { platforms } from "../lib/content/platforms";
  import {
    faqHeading,
    featuresHeading,
    gettingStarted,
    hero,
    resources,
    resourcesHeading,
  } from "../lib/content/site";
  import { terminalExample } from "../lib/content/terminal";
</script>

<main id="main">
  <section class="hero" id="top" aria-labelledby="hero-title">
    <div class="container hero-grid">
      <div class="hero-copy">
        <p class="hero-kicker">{hero.kicker}</p>
        <h1 id="hero-title">
          {hero.titleLead}
          <span class="accent">{hero.titleAccent}</span>
        </h1>
        <p class="hero-lead">{hero.description}</p>

        <div class="hero-actions">
          <ButtonLink href={links.releases} external variant="primary">
            {hero.primaryCta}
          </ButtonLink>
          <ButtonLink href={links.docs.usage} external variant="secondary">
            {hero.secondaryCta}
          </ButtonLink>
        </div>
      </div>

      <div class="hero-terminal">
        <TerminalWindow blocks={terminalExample} logo={asciiLogo} />
      </div>
    </div>
  </section>

  <section class="support" aria-labelledby="support-title">
    <div class="container">
      <h2 id="support-title" class="visually-hidden">支持与发布信息</h2>

      <div class="support-panel">
        <div class="support-platforms">
          <p class="support-label">支持平台</p>
          <SupportMatrix {platforms} />
        </div>

        <div class="support-facts">
          <p class="support-label">许可证</p>
          <p class="support-value">{brand.license}</p>
          <p class="support-hint">便携版 zip · 开源</p>
        </div>

        <div class="support-links">
          <a
            class="support-link"
            href={links.releases}
            target="_blank"
            rel="noopener noreferrer"
          >
            GitHub Releases
            <ArrowUpRightIcon size={16} aria-hidden="true" />
          </a>
          <a
            class="support-link"
            href={links.cnbReleases}
            target="_blank"
            rel="noopener noreferrer"
          >
            CNB Releases
            <ArrowUpRightIcon size={16} aria-hidden="true" />
          </a>
        </div>
      </div>
    </div>
  </section>

  <section
    class="section features"
    id="features"
    aria-labelledby="features-title"
  >
    <div class="container">
      <SectionHeading
        id="features-title"
        eyebrow={featuresHeading.eyebrow}
        title={featuresHeading.title}
        description={featuresHeading.description}
      />

      <div class="feature-grid">
        {#each features as feature (feature.title)}
          <FeatureCard {feature} />
        {/each}
      </div>
    </div>
  </section>

  <section class="start" id="start" aria-labelledby="start-title">
    <div class="container">
      <SectionHeading
        id="start-title"
        eyebrow={gettingStarted.eyebrow}
        title={gettingStarted.title}
        description={gettingStarted.description}
      />

      <StepList steps={gettingStarted.steps} />

      <p class="start-note">{gettingStarted.note}</p>
    </div>
  </section>

  <section class="section docs" id="docs" aria-labelledby="docs-title">
    <div class="container">
      <SectionHeading
        id="docs-title"
        eyebrow={resourcesHeading.eyebrow}
        title={resourcesHeading.title}
      />

      <ul class="resource-grid">
        {#each resources as resource (resource.href)}
          <li>
            <ResourceLink {resource} />
          </li>
        {/each}
      </ul>
    </div>
  </section>

  <section class="section faq" id="faq" aria-labelledby="faq-title">
    <div class="container">
      <SectionHeading
        id="faq-title"
        title={faqHeading.title}
        description={faqHeading.description}
      />

      <FaqList items={faq} />
    </div>
  </section>
</main>

<style>
  .hero {
    padding: clamp(3.25rem, 6vw, 5rem) 0 clamp(2.25rem, 4vw, 3.25rem);
  }

  .hero-grid {
    display: grid;
    grid-template-columns: minmax(0, 1.08fr) minmax(0, 0.92fr);
    gap: clamp(2rem, 5vw, 4.25rem);
    align-items: center;
  }

  .hero-copy {
    min-width: 0;
  }

  .hero-kicker {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    margin-bottom: 1.2rem;
    color: var(--accent);
    font-family: var(--font-mono);
    font-size: 0.78rem;
    letter-spacing: 0.08em;
  }

  .hero-kicker::before {
    content: "";
    width: 1.6rem;
    height: 1px;
    background: currentColor;
  }

  h1 {
    color: var(--text);
    font-size: clamp(2.35rem, 5.2vw, 4rem);
    font-weight: 700;
    line-height: 1.14;
    letter-spacing: -0.035em;
    text-wrap: balance;
  }

  h1 .accent {
    color: var(--accent);
  }

  .hero-lead {
    max-width: 34rem;
    margin-top: 1.3rem;
    color: var(--text-muted);
    font-size: clamp(1rem, 1.3vw, 1.08rem);
    line-height: 1.85;
  }

  .hero-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.75rem;
    margin-top: 1.9rem;
  }

  .hero-terminal {
    min-width: 0;
  }

  .support {
    padding-bottom: clamp(1.5rem, 3vw, 2rem);
  }

  .support-panel {
    display: grid;
    grid-template-columns: minmax(0, 1.6fr) minmax(0, 1fr) auto;
    align-items: center;
    gap: clamp(1.25rem, 3vw, 2.25rem);
    padding: 1.3rem 1.5rem;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
  }

  .support-label {
    margin-bottom: 0.5rem;
    color: var(--text-subtle);
    font-family: var(--font-mono);
    font-size: 0.7rem;
    letter-spacing: 0.08em;
  }

  .support-value {
    color: var(--text);
    font-family: var(--font-mono);
    font-size: 0.82rem;
  }

  .support-hint {
    margin-top: 0.25rem;
    color: var(--text-muted);
    font-size: 0.8rem;
  }

  .support-links {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.45rem;
  }

  .support-link {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    color: var(--accent);
    font-size: 0.86rem;
    font-weight: 600;
    text-decoration: none;
    white-space: nowrap;
  }

  .support-link:hover {
    color: var(--accent-hover);
    text-decoration: underline;
  }

  .section {
    padding: var(--section-space) 0;
  }

  .features {
    padding-top: clamp(3rem, 6vw, 4.5rem);
  }

  .feature-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: clamp(0.9rem, 2vw, 1.25rem);
  }

  .start {
    padding: var(--section-space) 0;
  }

  .start-note {
    margin-top: 2rem;
    padding: 0.85rem 1rem;
    color: var(--text-muted);
    font-size: 0.87rem;
    line-height: 1.75;
    background: var(--surface);
    border: 1px solid var(--border);
    border-left: 3px solid var(--accent);
    border-radius: 0 var(--radius-sm) var(--radius-sm) 0;
  }

  .docs {
    padding-bottom: clamp(3rem, 6vw, 4.5rem);
  }

  .resource-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: clamp(0.9rem, 2vw, 1.25rem);
  }

  .resource-grid > li {
    display: flex;
    min-width: 0;
  }

  .faq {
    padding-top: clamp(3rem, 6vw, 4.5rem);
  }

  @media (max-width: 960px) {
    .hero-grid {
      grid-template-columns: 1fr;
    }

    .hero-terminal {
      max-width: 640px;
    }

    .support-panel {
      grid-template-columns: 1fr;
      gap: 1.25rem;
    }

    .support-links {
      justify-self: start;
    }

    .resource-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  @media (max-width: 760px) {
    .feature-grid {
      grid-template-columns: 1fr;
    }
  }

  @media (max-width: 620px) {
    .resource-grid {
      grid-template-columns: 1fr;
    }
  }

  @media (max-width: 520px) {
    .hero-actions {
      flex-direction: column;
      align-items: stretch;
    }
  }
</style>
