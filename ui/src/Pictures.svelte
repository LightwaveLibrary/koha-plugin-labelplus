<script>
  let { views } = $props();
</script>

{#each views.filter((v) => v.m) as v (v.id)}
  <image href={v.href} width="100" height="100" preserveAspectRatio="none" opacity={v.opacity} transform="matrix({v.m.join(' ')}) scale(.01)" />
{/each}
