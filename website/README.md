# couqs.my.id

Static website for couqs. No framework, no tracking, no build step needed to publish:
the finished files are in `public/`.

## Publish

Point the host at the `website/public` folder (no build command).
For Vercel: Root Directory `website/public`, Framework Preset "Other", Build Command empty.
Domain: `couqs.my.id`.

## Change the text

Pages live in `content.py` (English and Indonesian). Code samples are run with the real
`coq` binary, so the outputs on the site are always real.

```
cargo build --release
python3 website/build.py        # rewrites website/public
```

`samples.json` caches the outputs, so the site can also be rebuilt without `coq`.
