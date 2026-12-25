# Brand logos

The logos in this folder are trademarks of their owners. dune shows them only to name the tools it can install.

- `agents/`: from [`@lobehub/icons-static-svg`](https://github.com/lobehub/lobe-icons) (MIT).
- `tools/` and `languages/`: from [`devicon`](https://github.com/devicons/devicon) (MIT).

`scripts/build-brand-logos.ts` copies them here (`bun run brands`) and recolors near-black fills to the v9 foreground so they read on dark surfaces, then redraws each one on a 16×16 pixel grid (`scripts/pixelate.ts`) to match the pixel style.
