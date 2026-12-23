---
name: web-scraping
description: Get data out of websites into a table, politely and so that it still works next week. Use to collect prices, listings, events or texts from pages, once or regularly.
license: MIT
metadata:
  title: Data from web pages
  group: code
  credit: Chuck
  hint: web pages into tables
  when: scrape/scraping/scraper/crawl/crawler, get all the/collect/collect all/extract/pull all/download all + from this website/from this page/from that page/from the site/from the website/from this site/from that site/from their website/on this page, prices/listings/events/products/articles + from this website/from the website/into a table/every day + website/page/site/scrape, from this website/from the website/from this page/from this site/from that site/from their site/from the site/from this shop/off this website/off this site/of this website + get/collect/extract/pull/save/grab/into a table/into excel/list of all/every/all
---

# Data from web pages

## Is there an easier way?

In this order, five minutes of looking save a day:

1. An official API, a download ("CSV", "Export"), an RSS feed, a `sitemap.xml`, open data.
2. **The page's own source**: open it in ```browse``` and look which requests it makes; often the data comes as finished JSON. Or it's in the page: `<script type="application/ld+json">`, `__NEXT_DATA__`.
3. Plain HTML by `curl`, taken apart with a parser.
4. A real browser, only when it doesn't work without.

## May one?

Public facts for one's own use are mostly fine. Look at `robots.txt` and the terms. Not without a second thought: behind a login, personal data of others, whole databases, texts and pictures to publish again. Don't break through what is meant to keep you out (captchas, blocks): say so and look for another source.

**Be a good guest**: one request at a time, a second or two between them, at night if it's much; keep each page you fetched on disk, so that a mistake in the parsing doesn't cost them a second visit. A 429 or 503 means slower, `Retry-After` counts.

## Build it

One page first. Print what you found beside what stands on the page. Then ten, then all.

```python
# /// script
# dependencies = ["httpx", "selectolax"]
# ///
import csv, pathlib, time, hashlib, httpx
from selectolax.parser import HTMLParser
cache = pathlib.Path("cache"); cache.mkdir(exist_ok=True)
def get(c, url):
    f = cache / hashlib.sha1(url.encode()).hexdigest()
    if not f.exists():
        time.sleep(1.5); r = c.get(url); r.raise_for_status(); f.write_text(r.text)
    return HTMLParser(f.read_text())
```

- Select by what means something (`[itemprop=price]`, `data-*`, the label beside it), not by `div > div:nth-child(3)` or `css-1x9fk2`.
- **Missing isn't zero.** A field that isn't found stays empty and is counted.
- Prices: "1.299,00 €" and "1,299.00": by the language of the page. Dates as `2026-03-31`. Keep the raw text in a column too, and the address and time of each row.
- Pages of a list: go on until there's no "next", or nothing new; note when the site stops at page 50.
- Duplicates by their id, not by their text.

## Check

How many does the site itself say ("312 results")? Do you have as many? Look at five rows by hand, first, last and three between, and at those with empty fields, the cheapest, the dearest. Give it as .xlsx with a sheet that says from where and when.

## Every day

A ```routine```, or a script with a timer (```skill automate```). **It must notice when the page was rebuilt**: fewer than half of yesterday's rows, or empty fields, is an error that somebody hears of, not a result. Save each day's state; what's new and what changed is mostly what they want to know. For "tell me when the price falls" ```daemon``` is enough.
