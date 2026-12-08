<script>
  import { reactionSvg } from '../ui.js';
  let { r } = $props();
</script>

<span class="rx" style:--c={r.color}>{@html reactionSvg(r)}</span>
