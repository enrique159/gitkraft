<template>
  <svg class="artwork" viewBox="0 0 560 228" fill="none" aria-hidden="true">
    <defs>
      <linearGradient id="front" x1="0" y1="0" x2=".35" y2="1">
        <stop stop-color="#b3a4ff" />
        <stop offset=".48" stop-color="#8870fa" />
        <stop offset="1" stop-color="#5d42df" />
      </linearGradient>
      <linearGradient id="back" x2=".75" y2=".95">
        <stop stop-color="#9982ff" />
        <stop offset="1" stop-color="#4933bd" />
      </linearGradient>
      <linearGradient id="paper" x2=".15" y2="1">
        <stop stop-color="#fff" />
        <stop offset="1" stop-color="#d2caff" />
      </linearGradient>
      <linearGradient id="branches">
        <stop stop-color="#8b74ff" stop-opacity="0" />
        <stop offset=".26" stop-color="#a893ff" />
        <stop offset=".76" stop-color="#a893ff" />
        <stop offset="1" stop-color="#8b74ff" stop-opacity="0" />
      </linearGradient>
      <radialGradient id="shadow">
        <stop stop-color="#5341c9" stop-opacity=".24" />
        <stop offset="1" stop-color="#6147e3" stop-opacity="0" />
      </radialGradient>
    </defs>
    <g stroke="url(#branches)" stroke-width="1.8">
      <path d="M0 128H560" stroke-dasharray="5 5" />
      <path
        d="M36 78H111C159 78 141 128 188 128H369C414 128 399 57 446 57H524"
      />
      <path
        d="M54 175H128C169 175 145 128 203 128H362C401 128 394 169 439 169H508"
        opacity=".6"
      />
    </g>
    <g stroke="#a28aff" stroke-width="2.5" fill="var(--canvas)">
      <circle cx="105" cy="78" r="6" />
      <circle cx="152" cy="128" r="5" />
      <circle cx="447" cy="57" r="6" />
      <circle cx="397" cy="128" r="5" />
      <circle cx="466" cy="169" r="5" opacity=".72" />
    </g>
    <g fill="#a38bff">
      <circle cx="80" cy="128" r="3.5" />
      <circle cx="128" cy="175" r="4" />
      <circle cx="479" cy="128" r="4" />
      <path
        d="M177 31q1 10 11 11-10 1-11 11-1-10-11-11 10-1 11-11ZM386 171q1 8 9 9-8 1-9 9-1-8-9-9 8-1 9-9Z"
      />
    </g>
    <ellipse cx="280" cy="200" rx="120" ry="18" fill="url(#shadow)" />
    <g transform="rotate(-7 280 120)">
      <path
        d="M193 58Q193 44 208 44H247Q254 44 259 50L270 62H349Q365 62 365 78V172Q365 190 349 190H209Q193 190 193 173Z"
        fill="url(#back)"
        stroke="#775bee"
        stroke-width="2"
      />
      <rect
        x="213"
        y="58"
        width="129"
        height="110"
        rx="9"
        transform="rotate(12 277 113)"
        fill="#d0c6ff"
        stroke="#eeeaff"
        stroke-width="2"
      />
      <g transform="rotate(-4 277 115)">
        <rect
          x="213"
          y="66"
          width="133"
          height="103"
          rx="8"
          fill="url(#paper)"
          stroke="#fff"
          stroke-width="2"
        />
        <path
          d="M228 80h32m9 0h13M228 89h67"
          stroke="#b5a7f4"
          stroke-width="4"
          stroke-linecap="round"
        />
      </g>
      <path
        d="M196 106Q195 95 208 95H365Q378 95 376 109L365 176Q363 190 350 190H208Q195 190 195 176Z"
        fill="#5136c8"
        transform="translate(0 4)"
      />
      <path
        d="M195 106Q194 94 208 94H365Q380 94 377 109L366 175Q364 190 350 190H208Q195 190 195 176Z"
        fill="url(#front)"
        stroke="#baaaff"
        stroke-width="1.6"
      />
      <path
        d="M199 99Q202 95 209 95H365Q372 95 375 100"
        stroke="white"
        stroke-opacity=".67"
        stroke-width="2"
      />
      <g stroke="white" stroke-width="5" stroke-linecap="round">
        <path d="M268 128v28m0-3c0-17 31-4 31-25" />
        <circle cx="268" cy="122" r="6" />
        <circle cx="268" cy="162" r="6" />
        <circle cx="299" cy="122" r="6" />
      </g>
    </g>
  </svg>
</template>
