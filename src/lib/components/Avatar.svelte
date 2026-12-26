<script lang="ts">
  import { initials } from '../format';
  let { name, size = 52 }: { name: string; size?: number } = $props();
  const hue = $derived([...name].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 360, 7));
</script>
<div class="av" style:width="{size}px" style:height="{size}px" style:background="hsl({hue} 45% 18%)" style:color="hsl({hue} 70% 72%)" style:font-size="{size * 0.4}px" aria-hidden="true">{initials(name)}</div>
<style>.av { border-radius: 10px; display: grid; place-items: center; font-weight: 700; flex: none; border: 1px solid var(--border-strong); letter-spacing: 0.5px; }</style>
