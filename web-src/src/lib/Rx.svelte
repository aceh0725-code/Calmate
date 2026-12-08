<script lang="ts">
  import { reactionSvg, type ReactionKind } from '../ui.ts';
  let { r }: { r: ReactionKind } = $props();
</script>

<span class="rx" style:--c={r.color}>{@html reactionSvg(r)}</span>
