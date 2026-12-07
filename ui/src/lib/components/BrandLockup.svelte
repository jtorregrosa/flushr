<script lang="ts">
  import { onMount } from 'svelte';
  import type { BrandMotion } from '../brand';

  /**
   * The flushr lockup for the top bar, in one colour: it takes `color`, so `text/primary` from
   * the top bar. Pixel-fitted: 19 px of artwork with an empty row above and below, so it
   * centres on whole pixels in the 47 px under the top bar rule. Source:
   * docs/design/brand/lockup-topbar.svg; at rest the parts below draw exactly that file. The
   * name comes first and the mark follows at x 51, in its own coordinates. It
   * ignores pointer events so a press lands on the element around it, which carries
   * `data-tauri-drag-region` (Tauri checks the press target, not its ancestors).
   *
   * `motion` follows the app (see `brandMotion`); Boot plays once on mount and holds any other
   * motion until it ends. The step and the three squares are the four pixels (`--i` 0..3):
   * every motion moves them with one pattern, in that order. DESIGN.md §9 describes the motions.
   */
  let { motion = 'rest' }: { motion?: BrandMotion } = $props();

  /** Boot's length: the last pixel lands at 1.32 s. */
  const BOOT_MS = 1350;

  let booting = $state(true);
  const active = $derived<BrandMotion>(booting ? 'boot' : motion);

  onMount(() => {
    const reduce = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;
    if (reduce) {
      booting = false;
      return;
    }
    const timer = setTimeout(() => {
      booting = false;
    }, BOOT_MS);
    return () => clearTimeout(timer);
  });
</script>

{#key active}
  <svg
    class="lockup m-{active}"
    data-motion={active}
    xmlns="http://www.w3.org/2000/svg"
    viewBox="0 -1 79 21"
    width="79"
    height="21"
    fill="currentColor"
    role="img"
    aria-label="flushr"
  >
    <g class="mark" shape-rendering="crispEdges" transform="translate(51 0)">
      <rect class="b1" x="0" y="0" width="17" height="5" />
      <rect class="b3" x="0" y="14" width="17" height="5" />
      <rect class="b2" x="4" y="7" width="17" height="5" />
      <rect class="s s0" style="--i: 0" x="21" y="9" width="2" height="3" />
      <rect class="s s1" style="--i: 1" x="24" y="7" width="2" height="2" />
      <rect class="s s2" style="--i: 2" x="24" y="10" width="1" height="1" />
      <rect class="s s3" style="--i: 3" x="27" y="9" width="1" height="1" />
      <rect class="k k0" x="17" y="7" width="4" height="5" />
      <rect class="k k1" x="14" y="7" width="3" height="5" />
      <rect class="k k2" x="11" y="7" width="3" height="5" />
      <rect class="k k3" x="8" y="7" width="3" height="5" />
      <rect class="k k4" x="4" y="7" width="4" height="5" />
    </g>
    <g class="name">
      <g transform="translate(0 19) scale(0.026 -0.026)">
        <path
          transform="translate(0 0)"
          d="M59.5 0V430.8H13.9V527.2H59.5V605.7Q59.5 657.7 73.1 685.7Q86.7 713.7 110.7 724.2Q134.7 734.7 167 734.7Q174.9 734.7 187.6 733Q200.3 731.4 213.5 729.1Q226.7 726.8 234.1 722.3V638.4H201.4Q186.5 638.4 180.6 628.7Q174.7 619 174.7 603.7V527.2H234.1V430.8H174.7V0Z"
        />
        <path transform="translate(237 0)" d="M42.4 0V724.2H157.4V0Z" />
        <path
          transform="translate(427 0)"
          d="M142.6 -12Q87.9 -12 63.2 21.1Q38.6 54.2 38.6 122.9V527.2H153.7V156.9Q153.7 144 155.5 133.2Q157.4 122.3 161.5 114.3Q165.6 106.3 173 102Q180.4 97.6 191.7 97.6Q210.6 97.6 223.3 111.5Q236.1 125.3 242.2 152.9Q248.3 180.5 248.3 220.5V527.2H363.3V0H264.1L256.7 64.5H252.7Q240.9 38.1 225 21.1Q209.1 4 188.9 -4Q168.7 -12 142.6 -12Z"
        />
        <path
          transform="translate(823 0)"
          d="M174.7 -12Q127.9 -12 97.8 -0.9Q67.7 10.2 50.7 30.7Q33.7 51.2 26.5 79.2Q19.4 107.2 19.4 140.2Q19.4 145 19.9 152.4Q20.4 159.9 21.4 167.3H124.1Q123.1 159.7 123.1 154.3Q123.1 148.9 123.1 142.9Q123.1 124 127.9 108.8Q132.8 93.5 144.1 84.6Q155.4 75.7 173.1 75.7Q191.5 75.7 202.6 83.1Q213.7 90.5 218.6 105.2Q223.6 119.8 223.6 141Q223.6 166.1 211.5 181Q199.5 195.8 180.5 205.9Q161.5 216 139.7 226Q119.9 234.7 99.9 246.2Q80 257.7 63.1 275.7Q46.3 293.7 36.2 320.7Q26.1 347.7 26.1 388.3Q26.1 427 37.8 455.3Q49.4 483.6 70.8 502.4Q92.2 521.2 120.3 530.2Q148.3 539.2 180.2 539.2Q213.9 539.2 240.8 530.7Q267.8 522.2 286.8 505.2Q305.8 488.2 315.8 464Q325.9 439.8 325.9 408.3Q325.9 400.3 325.4 390.7Q324.9 381.1 323.9 373.1H222V396.4Q222 416.2 216.4 428Q210.7 439.8 200.8 445.7Q190.9 451.5 177.8 451.5Q167.1 451.5 158.7 447.7Q150.3 443.8 144.5 436.3Q138.8 428.8 136 419Q133.2 409.2 133.2 396.5Q133.2 374.8 145.2 360.7Q157.1 346.5 176.3 337.5Q195.6 328.4 217.5 319.2Q238.3 310.4 259.5 299Q280.8 287.6 298.5 270.2Q316.2 252.8 327 226.5Q337.7 200.3 337.7 160.3Q337.7 115 325.8 82.7Q313.9 50.3 292.1 29.3Q270.3 8.2 240.7 -1.9Q211 -12 174.7 -12Z"
        />
        <path
          transform="translate(1173 0)"
          d="M42.4 0V724.2H157.4V473.2H162.2Q173.2 496.1 188 510.7Q202.8 525.2 222.3 532.2Q241.8 539.2 265.4 539.2Q301.7 539.2 323.8 524.6Q346 509.9 356.5 480.2Q367.1 450.5 367.1 404.3V0H252V370.3Q252 383 250.3 393.8Q248.5 404.7 244.3 412.7Q240.1 420.7 232.6 425.2Q225.1 429.6 213.6 429.6Q195.1 429.6 182.5 415.8Q169.8 401.9 163.6 374.8Q157.4 347.7 157.4 306.7V0Z"
        />
        <path
          transform="translate(1568 0)"
          d="M42.4 0V527.2H139.1L146.6 456.4H150.6Q159.1 483.6 171.3 501.7Q183.5 519.8 199 529.5Q214.5 539.2 232.9 539.2Q240.1 539.2 247.3 538.1Q254.4 537 261.9 533.8V410.5H222.2Q205.3 410.5 193.1 402.4Q181 394.3 172.9 378.2Q164.9 362.1 161.2 336.6Q157.4 311.2 157.4 276.5V0Z"
        />
      </g>
    </g>
  </svg>
{/key}

<style>
  .lockup {
    --shift: 4px;
    --travel: 5px;

    display: block;
    /* The mark ends the lockup: the travelling pixels may leave its right edge. */
    overflow: visible;
    pointer-events: none;
  }

  .b1,
  .b2,
  .b3,
  .s,
  .k,
  .name {
    transform-box: fill-box;
  }

  .b1,
  .b2,
  .b3 {
    transform-origin: 0 50%;
  }

  .s,
  .k {
    transform-origin: 50% 50%;
  }

  /* The flush blocks exist only while flushing; at rest the middle bar is one rect. */
  .k {
    display: none;
  }

  /* Boot, once: the outer bars draw, the middle bar slides out, the pixels break off in order. */
  .m-boot .b1 {
    animation: grow 0.42s var(--motion-ease) both;
  }

  .m-boot .b3 {
    animation: grow 0.42s var(--motion-ease) 0.09s both;
  }

  .m-boot .b2 {
    animation: boot-bar 0.8s var(--motion-ease) 0.18s both;
  }

  .m-boot .s {
    animation: pop 0.26s var(--motion-ease) calc(0.82s + var(--i) * 0.08s) both;
  }

  .m-boot .name {
    animation: fade-in 0.4s var(--motion-ease) 0.55s both;
  }

  @keyframes grow {
    from {
      transform: scaleX(0);
    }
  }

  @keyframes boot-bar {
    0% {
      transform: translateX(calc(-1 * var(--shift))) scaleX(0);
    }
    55% {
      transform: translateX(calc(-1 * var(--shift))) scaleX(1);
    }
    100% {
      transform: none;
    }
  }

  @keyframes pop {
    from {
      opacity: 0;
      transform: translateX(calc(-0.6 * var(--shift)));
    }
  }

  @keyframes fade-in {
    from {
      opacity: 0;
    }
  }

  /* Index, loop: the bars, then the pixels, are read in turn, top to bottom. */
  .m-index .b1 {
    animation: dim 1.8s var(--motion-ease) infinite;
  }

  .m-index .b2 {
    animation: dim 1.8s var(--motion-ease) 0.3s infinite;
  }

  .m-index .s {
    animation: dim 1.8s var(--motion-ease) calc(0.36s + var(--i) * 0.06s) infinite;
  }

  .m-index .b3 {
    animation: dim 1.8s var(--motion-ease) 0.6s infinite;
  }

  @keyframes dim {
    0%,
    45%,
    100% {
      opacity: 1;
    }
    20% {
      opacity: 0.25;
    }
  }

  /* Scan, loop: the pixels leave the stack one after another, in pixel steps, and come back. */
  .m-scan .s {
    animation: emit 1.6s calc(var(--i) * 0.4s) infinite both;
  }

  @keyframes emit {
    0% {
      transform: none;
      opacity: 1;
      animation-timing-function: steps(4, end);
    }
    50% {
      transform: translateX(var(--travel));
      opacity: 0;
      animation-timing-function: steps(1, end);
    }
    51% {
      transform: none;
      opacity: 0;
      animation-timing-function: steps(3, end);
    }
    100% {
      transform: none;
      opacity: 1;
    }
  }

  /*
   * Flush, one 2.6 s loop with explicit times: the pixels (outside in), then the bar blocks (right
   * to left) break off, shrink and leave. Touching anti-aliased blocks show a hairline seam, so
   * the solid bar stays under them and drops one block as that block leaves; then it regrows in
   * one piece and the pixels return in order.
   */
  .m-flush .k {
    display: inline;
  }

  .m-flush .s0 {
    animation: flush-s0 2.6s infinite;
  }
  .m-flush .s1 {
    animation: flush-s1 2.6s infinite;
  }
  .m-flush .s2 {
    animation: flush-s2 2.6s infinite;
  }
  .m-flush .s3 {
    animation: flush-s3 2.6s infinite;
  }
  .m-flush .k0 {
    animation: flush-k0 2.6s infinite;
  }
  .m-flush .k1 {
    animation: flush-k1 2.6s infinite;
  }
  .m-flush .k2 {
    animation: flush-k2 2.6s infinite;
  }
  .m-flush .k3 {
    animation: flush-k3 2.6s infinite;
  }
  .m-flush .k4 {
    animation: flush-k4 2.6s infinite;
  }
  .m-flush .b2 {
    animation: flush-bar 2.6s infinite;
  }

  @keyframes flush-s0 {
    0% {
      transform: none;
      opacity: 1;
    }
    8.08% {
      transform: none;
      opacity: 1;
      animation-timing-function: var(--motion-ease);
    }
    31.15% {
      transform: translateX(var(--travel)) scale(0.35);
      opacity: 0;
      animation-timing-function: linear;
    }
    31.54% {
      transform: translateX(calc(-0.6 * var(--shift)));
      opacity: 0;
      animation-timing-function: linear;
    }
    64.23% {
      transform: translateX(calc(-0.6 * var(--shift)));
      opacity: 0;
      animation-timing-function: var(--motion-ease);
    }
    74.23% {
      transform: none;
      opacity: 1;
    }
    100% {
      transform: none;
      opacity: 1;
    }
  }
  @keyframes flush-s1 {
    0% {
      transform: none;
      opacity: 1;
    }
    5.38% {
      transform: none;
      opacity: 1;
      animation-timing-function: var(--motion-ease);
    }
    28.46% {
      transform: translateX(var(--travel)) scale(0.35);
      opacity: 0;
      animation-timing-function: linear;
    }
    28.85% {
      transform: translateX(calc(-0.6 * var(--shift)));
      opacity: 0;
      animation-timing-function: linear;
    }
    66.92% {
      transform: translateX(calc(-0.6 * var(--shift)));
      opacity: 0;
      animation-timing-function: var(--motion-ease);
    }
    76.92% {
      transform: none;
      opacity: 1;
    }
    100% {
      transform: none;
      opacity: 1;
    }
  }
  @keyframes flush-s2 {
    0% {
      transform: none;
      opacity: 1;
    }
    2.69% {
      transform: none;
      opacity: 1;
      animation-timing-function: var(--motion-ease);
    }
    25.77% {
      transform: translateX(var(--travel)) scale(0.35);
      opacity: 0;
      animation-timing-function: linear;
    }
    26.15% {
      transform: translateX(calc(-0.6 * var(--shift)));
      opacity: 0;
      animation-timing-function: linear;
    }
    69.62% {
      transform: translateX(calc(-0.6 * var(--shift)));
      opacity: 0;
      animation-timing-function: var(--motion-ease);
    }
    79.62% {
      transform: none;
      opacity: 1;
    }
    100% {
      transform: none;
      opacity: 1;
    }
  }
  @keyframes flush-s3 {
    0% {
      transform: none;
      opacity: 1;
    }
    0% {
      transform: none;
      opacity: 1;
      animation-timing-function: var(--motion-ease);
    }
    23.08% {
      transform: translateX(var(--travel)) scale(0.35);
      opacity: 0;
      animation-timing-function: linear;
    }
    23.46% {
      transform: translateX(calc(-0.6 * var(--shift)));
      opacity: 0;
      animation-timing-function: linear;
    }
    72.31% {
      transform: translateX(calc(-0.6 * var(--shift)));
      opacity: 0;
      animation-timing-function: var(--motion-ease);
    }
    82.31% {
      transform: none;
      opacity: 1;
    }
    100% {
      transform: none;
      opacity: 1;
    }
  }
  @keyframes flush-k0 {
    0% {
      transform: none;
      opacity: 1;
    }
    10.77% {
      transform: none;
      opacity: 1;
      animation-timing-function: var(--motion-ease);
    }
    33.85% {
      transform: translateX(var(--travel)) scale(0.35);
      opacity: 0;
      animation-timing-function: linear;
    }
    34.23% {
      transform: none;
      opacity: 0;
      animation-timing-function: linear;
    }
    65.38% {
      transform: none;
      opacity: 0;
      animation-timing-function: linear;
    }
    65.77% {
      transform: none;
      opacity: 1;
    }
    100% {
      transform: none;
      opacity: 1;
    }
  }
  @keyframes flush-k1 {
    0% {
      transform: none;
      opacity: 1;
    }
    13.46% {
      transform: none;
      opacity: 1;
      animation-timing-function: var(--motion-ease);
    }
    36.54% {
      transform: translateX(var(--travel)) scale(0.35);
      opacity: 0;
      animation-timing-function: linear;
    }
    36.92% {
      transform: none;
      opacity: 0;
      animation-timing-function: linear;
    }
    65.38% {
      transform: none;
      opacity: 0;
      animation-timing-function: linear;
    }
    65.77% {
      transform: none;
      opacity: 1;
    }
    100% {
      transform: none;
      opacity: 1;
    }
  }
  @keyframes flush-k2 {
    0% {
      transform: none;
      opacity: 1;
    }
    16.15% {
      transform: none;
      opacity: 1;
      animation-timing-function: var(--motion-ease);
    }
    39.23% {
      transform: translateX(var(--travel)) scale(0.35);
      opacity: 0;
      animation-timing-function: linear;
    }
    39.62% {
      transform: none;
      opacity: 0;
      animation-timing-function: linear;
    }
    65.38% {
      transform: none;
      opacity: 0;
      animation-timing-function: linear;
    }
    65.77% {
      transform: none;
      opacity: 1;
    }
    100% {
      transform: none;
      opacity: 1;
    }
  }
  @keyframes flush-k3 {
    0% {
      transform: none;
      opacity: 1;
    }
    18.85% {
      transform: none;
      opacity: 1;
      animation-timing-function: var(--motion-ease);
    }
    41.92% {
      transform: translateX(var(--travel)) scale(0.35);
      opacity: 0;
      animation-timing-function: linear;
    }
    42.31% {
      transform: none;
      opacity: 0;
      animation-timing-function: linear;
    }
    65.38% {
      transform: none;
      opacity: 0;
      animation-timing-function: linear;
    }
    65.77% {
      transform: none;
      opacity: 1;
    }
    100% {
      transform: none;
      opacity: 1;
    }
  }
  @keyframes flush-k4 {
    0% {
      transform: none;
      opacity: 1;
    }
    21.54% {
      transform: none;
      opacity: 1;
      animation-timing-function: var(--motion-ease);
    }
    44.62% {
      transform: translateX(var(--travel)) scale(0.35);
      opacity: 0;
      animation-timing-function: linear;
    }
    45% {
      transform: none;
      opacity: 0;
      animation-timing-function: linear;
    }
    65.38% {
      transform: none;
      opacity: 0;
      animation-timing-function: linear;
    }
    65.77% {
      transform: none;
      opacity: 1;
    }
    100% {
      transform: none;
      opacity: 1;
    }
  }
  @keyframes flush-bar {
    0% {
      transform: scaleX(1);
    }
    10.77% {
      transform: scaleX(1);
      animation-timing-function: linear;
    }
    10.81% {
      transform: scaleX(0.7647);
    }
    13.46% {
      transform: scaleX(0.7647);
      animation-timing-function: linear;
    }
    13.50% {
      transform: scaleX(0.5882);
    }
    16.15% {
      transform: scaleX(0.5882);
      animation-timing-function: linear;
    }
    16.19% {
      transform: scaleX(0.4118);
    }
    18.85% {
      transform: scaleX(0.4118);
      animation-timing-function: linear;
    }
    18.88% {
      transform: scaleX(0.2353);
    }
    21.54% {
      transform: scaleX(0.2353);
      animation-timing-function: linear;
    }
    21.58% {
      transform: scaleX(0);
    }
    48.08% {
      transform: scaleX(0);
      animation-timing-function: var(--motion-ease);
    }
    63.46% {
      transform: scaleX(1);
    }
    100% {
      transform: scaleX(1);
    }
  }

  /* Done, once: the pixels go, the bar steps back into three equal bars, then the mark returns. */
  .m-done .s {
    animation: done-pixel 2.6s var(--motion-ease) calc(var(--i) * 0.06s) both;
  }

  .m-done .b2 {
    animation: done-bar 2.6s var(--motion-ease) both;
  }

  @keyframes done-pixel {
    0% {
      opacity: 1;
      transform: none;
    }
    18%,
    80% {
      opacity: 0;
      transform: translateX(calc(0.8 * var(--shift)));
    }
    100% {
      opacity: 1;
      transform: none;
    }
  }

  @keyframes done-bar {
    0%,
    18% {
      transform: none;
    }
    40%,
    74% {
      transform: translateX(calc(-1 * var(--shift)));
    }
    94%,
    100% {
      transform: none;
    }
  }

  /* Reduced motion: nothing moves; busy states only fade the four pixels in turn. */
  @media (prefers-reduced-motion: reduce) {
    .lockup * {
      animation: none !important;
    }

    .m-flush .k {
      display: none;
    }

    .m-index .s,
    .m-scan .s,
    .m-flush .s {
      animation: breathe 2.4s ease-in-out calc(var(--i) * 0.15s) infinite !important;
    }
  }

  @keyframes breathe {
    50% {
      opacity: 0.3;
    }
  }
</style>
