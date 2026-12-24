# Fonts

Scientifica (SIL OFL 1.1, see `LICENSE-scientifica.txt`), from the owner's patched build in `pixelart-nerdfont/out/`, subset to Latin, punctuation, arrows, box drawing and symbols:

```sh
nix-shell -p python3Packages.fonttools python3Packages.brotli --run \
  'pyftsubset ScientificaNerdFont-Regular.ttf --flavor=woff2 --layout-features="*" \
    --unicodes="U+0020-007E,U+00A0-00FF,U+0131,U+0152-0153,U+02C6,U+02DA,U+02DC,U+2000-206F,U+2190-21FF,U+2200-22FF,U+2500-259F,U+25A0-25FF,U+2600-26FF,U+2700-27BF,U+20AC,U+2122" \
    --output-file=scientifica-regular.woff2'
```

Repeat for Bold and Italic.
