<script lang="ts">
  /** Placeholder mark (a stylised "C") until the official Cindrix dragon artwork is supplied as an asset. */
  let { size = 44 }: { size?: number } = $props();
</script>
<svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
  <defs><linearGradient id="lg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#7cc4ff" /><stop offset="1" stop-color="#2f7fb0" /></linearGradient></defs>
  <path d="M46 14 A22 22 0 1 0 46 50" fill="none" stroke="url(#lg)" stroke-width="9" stroke-linecap="round" />
  <path d="M40 10 l12 4 -7 9z" fill="#7cc4ff" />
</svg>
