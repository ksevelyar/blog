# RSS

## Requirements

* Generate an RSS 2.0 feed at `/rss.xml`.
* Include all posts newest first.
* Include each post title, absolute URL, stable GUID, RFC 822 publication date, and full rendered HTML.
* Use `SITE_URL` for absolute URLs.
* Advertise the feed in every generated page.
* Link to the feed from the right side of the post-index header.

## Behavioural scenarios

### Generates RSS feed with posts in publication order

1. Add a post titled `Newer post` dated `Tue, 31 Mar 2026 14:30:00 +0300` and a post titled `Older post` dated `Sat, 01 Mar 2025 08:15:00 +0300`, each with a body.
2. Generate the site with `SITE_URL` set to `https://ksevelyar.dev`.
3. Check that `/rss.xml` lists the newer post before the older post.
4. Check that each entry contains its absolute URL, matching GUID, publication date, and rendered title and body.
5. Check that the feed includes the absolute site and feed URLs.
