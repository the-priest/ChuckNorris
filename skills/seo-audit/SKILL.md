---
name: seo-audit
description: Find out why a site isn't found on Google or by AI assistants, and what to fix first. Use for SEO checks, a drop in visitors, page titles, sitemaps or structured data.
license: MIT
metadata:
  title: SEO check
  group: work
  credit: Corey Haines (seo-audit, ai-seo, schema)
  hint: found on Google
  when: not on google, google ranking, search ranking, lost traffic, traffic dropped, meta description, my seo, the seo, seo audit, seo check, improve seo, found on google, show up on google, google/bing/search engine/search engines/search results/search + show up/rank/ranking/found/find my/visitors from/traffic/doesnt show/not indexed/indexed/lost half/rank higher + site/website/page/shop/visitors/my/we/our, seo, sitemap, higher/rank/ranking/first page/found/up/visible/top/listed/show up/appear + on google/in google/google search/search engines/in search results/on bing
---

# SEO check

In the order in which it counts: can it be found, is it quick, does it say what it's about, is it good, does anyone point to it. A site that Google can't read doesn't need better titles.

## 1. Can it be found?

Look at the site itself: `curl -sIL`, `curl -s | …`, ```browse``` for what JavaScript puts in.
- `robots.txt` blocks nothing it shouldn't. `sitemap.xml` is there, names only pages that answer 200.
- No stray `noindex` (in the page *and* in the `X-Robots-Tag` header).
- One address per page: http → https, www or not, slash or not; `canonical` points at itself or the right one.
- No chains of redirects, no 404 on links of its own. Every important page within three clicks from the start.
- The text is in the HTML, not only after JavaScript. Look at both.
- `site:example.com` in a search gives a first idea; Search Console (theirs) knows it exactly.

## 2. Quick and on phones

LCP under 2.5 s, INP under 200 ms, CLS under 0.1. Readable on a phone, no windows over the text.

## 3. Does each page say what it's about?

- Title: its own, 50 to 60 characters, the main thing first. Description: 150 or so, makes you want to click.
- One `h1`; headings in order; the first paragraph answers the question.
- Pictures with `alt`, files with real names. Links with words that say where they go.
- Structured data that fits (Product, Article, LocalBusiness, FAQ, Breadcrumb) and only for what can be seen on the page. (Scripts can add it later: look in the rendered page before you say it's missing.)
- Two pages after the same words get in each other's way: join them.

## 4. Is it good?

What do people who search this want: to know, to compare, to buy? Look at who is on top and what they have that this page hasn't. Something of its own: numbers, pictures, experience, a name behind it. Thin pages: better, joined, or gone.

**For AI assistants**: a clear answer in two or three sentences right at the top of a section, facts with sources and dates, tables, the same facts about the firm everywhere. Look whether `robots.txt` lets in the bots they want.

## 5. Report

The three things that bring most, first. Then a table: what, where (address), proof, how to fix, effort, effect. Only what you saw yourself, with what you couldn't see (Search Console, Analytics) named. No promises about places on Google.

Fix it if the site's files are here and they want that; then check it again.
