<!-- "Me" tab: the account and settings list (the old menu sheet) as a page. -->
<script lang="ts">
  import Menu from '../sheets/Menu.svelte';
  import NavBar from '../lib/NavBar.svelte';
  import { t } from '../i18n.svelte.ts';
</script>

<main>
  <header class="top"><div class="top-title">{t('tab.me')}</div></header>
  <section class="me-card"><Menu close={() => {}} /></section>
  <NavBar active="me" />
</main>

<style>
  .me-card { background: var(--card); border-radius: 22px; box-shadow: var(--shadow); padding: 16px; }
</style>
