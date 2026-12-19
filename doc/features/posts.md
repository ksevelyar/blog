# Posts

## Requirements

* Posts have YAML front matter with an RFC 822 publication timestamp and timezone offset.
* Generated post slugs are unique.
* Posts have a nonempty level-one Markdown heading.

## Behavioural scenarios

### Generates yearless post URLs and formatted timestamps

1. Add `2026-sample-post.md` with the title `Sample post` and publication date `Tue, 31 Mar 2026 14:30:00 +0300`, and `static/older-post.md` dated `Sat, 01 Mar 2025 08:15:00 +0300`.
2. Generate the site.
3. Check that the index links to `/sample-post/` before the older post and displays `31.03.2026 14:30` with a non-breaking space between the date and time.
4. Check that the generated post appears at `/sample-post/`, not `/2026-sample-post/`, and contains its title, date, and body.
5. Check that the index and post display `🐗`, and that the stylesheet sets the post heading color to `#d5aa2a`.

### Rejects posts with duplicate generated slugs

1. Add `2025-example.md` and `2026-example.md`, each with a valid date and title.
2. Generate the site.
3. Check that generation fails and reports the duplicate slug `example`.

### Rejects posts without publication dates

1. Add a post with empty front matter and a title.
2. Generate the site.
3. Check that generation fails and reports the missing date field.

### Rejects posts with invalid publication dates

1. Add a titled post with the publication date `Mon, 30 Feb 2026 09:00:00 +0300`.
2. Generate the site.
3. Check that generation fails and reports an invalid publication timestamp.

### Panics for posts without titles

1. Add `missing-title.md` with a valid date and a paragraph, but no heading.
2. Generate the site.
3. Check that the process exits with code `101` and reports `missing-title.md`.
