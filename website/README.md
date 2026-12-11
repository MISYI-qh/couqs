# couqs.my.id

Static website for couqs. No framework, no tracking, no build step needed to publish:
the finished files are in `public/`.

## Publish

Point the host at the `website/public` folder (no build command).
For Vercel: Root Directory `website/public`, Framework Preset "Other", Build Command empty.
Domain: `couqs.my.id`.

## Change the text

Pages live in `content.py` (English and Indonesian). Code samples are run with the real
`chyls` binary, so the outputs on the site are always real.

```
cargo build --release
python3 website/build.py        # rewrites website/public
```

`samples.json` caches the outputs, so the site can also be rebuilt without `chyls`.

## Hosting

Hosted on Vercel (project `couqs`, team Misyi, repository MISYI-qh/couqs), Root Directory `website/public`, no build command.
Every push to `main` publishes the site. Domains: `couqs.my.id` (and `www.couqs.my.id`, which redirects to it).
DNS is managed outside Vercel: point `couqs.my.id` and `www` at Vercel in the DNS panel.
