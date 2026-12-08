<!-- The toast from toast.svelte.ts: fades up above the bottom bar, then away. -->
<script lang="ts">
  import { toastState } from '../toast.svelte.ts';
</script>

<div class="toast" class:on={toastState.on} role="status">{toastState.msg}</div>

<style>
  .toast { position: fixed; left: 50%; bottom: calc(env(safe-area-inset-bottom) + 90px); transform: translate(-50%, 20px); opacity: 0; background: rgba(40,30,25,.9); color: #fff; padding: 10px 16px; border-radius: 999px; font-size: 14px; transition: .2s; pointer-events: none; z-index: 20; white-space: nowrap; }
  .on { opacity: 1; transform: translate(-50%, 0); }
</style>
