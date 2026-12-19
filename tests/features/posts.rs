use super::support::TemporarySite;

#[test]
fn generates_yearless_post_urls_and_formatted_timestamps() {
    let temporary_site = TemporarySite::create("post-pages");
    temporary_site.write_post(
        "2026-sample-post.md",
        "---\ndate: Tue, 31 Mar 2026 14:30:00 +0300\n---\n\n# Sample post\n\nA paragraph in the post.\n\n[A post link](https://example.com)\n\n## Section\n\n### Subsection\n\n#### Unclassed heading\n",
    );
    temporary_site.write_post(
        "static/older-post.md",
        "---\ndate: Sat, 01 Mar 2025 08:15:00 +0300\n---\n\n# Older post\n",
    );

    let generation_output = temporary_site.run_generator();
    assert!(
        generation_output.status.success(),
        "site generation failed: {}",
        String::from_utf8_lossy(&generation_output.stderr)
    );

    let generated_index = temporary_site.read_generated_file("index.html");
    let yearless_post_link_position = generated_index
        .find("href=\"/sample-post/\"")
        .expect("the generated index should link to the yearless post URL");
    let older_post_link_position = generated_index
        .find("href=\"/older-post/\"")
        .expect("the generated index should link to the older post URL");
    assert!(yearless_post_link_position < older_post_link_position);
    assert!(generated_index.contains("31.03.2026\u{00a0}14:30"));
    assert!(generated_index.contains("<div class=root>"));
    assert!(generated_index.contains("<div class=heading><h1 class=header-1>Posts</h1>"));
    assert!(generated_index.contains("<a class=\"link heading__aside\" href=\"/rss.xml\">RSS</a>"));
    assert!(generated_index.contains("<div class=posts__item>"));
    assert!(generated_index.contains("<span class=datetime>31.03.2026\u{00a0}14:30</span>"));
    assert!(generated_index.contains("<title>Posts</title>"));
    assert!(generated_index.contains("🐗"));
    assert!(!generated_index.contains("<main>"));
    assert!(!generated_index.contains("<ul>"));
    assert!(!generated_index.contains("<li>"));
    assert!(!generated_index.contains("<time>"));
    assert!(!temporary_site.generated_file_exists("assets/index.html"));
    assert!(temporary_site.generated_file_exists("sample-post/index.html"));
    assert!(!temporary_site.generated_file_exists("2026-sample-post/index.html"));

    let generated_post = temporary_site.read_generated_file("sample-post/index.html");
    assert!(generated_post.contains("<title>Sample post</title>"));
    assert!(generated_post.contains("<div class=heading><h1 class=header-1>Sample post</h1>"));
    assert!(generated_post.contains("<h2 class=header-2>Section</h2>"));
    assert!(generated_post.contains("<h3 class=header-3>Subsection</h3>"));
    assert!(generated_post.contains("<h4>Unclassed heading</h4>"));
    assert!(
        generated_post
            .contains("<span class=\"datetime heading__aside\">31.03.2026\u{00a0}14:30</span>")
    );
    assert!(generated_post.contains("<a class=link href="));
    assert!(generated_post.contains("A paragraph in the post."));
    assert!(generated_post.contains("🐗"));
    assert!(!generated_post.contains("<main>"));
    assert!(!generated_post.contains("<ul>"));
    assert!(!generated_post.contains("<li>"));
    assert!(!generated_post.contains("<time>"));

    let generated_stylesheet = temporary_site.read_generated_file("assets/blog.css");
    assert!(generated_stylesheet.contains("min(80ch"));
    assert!(generated_stylesheet.contains("--palette-heading: #d5aa2a"));
    assert!(generated_stylesheet.contains("--palette-foreground: #c8c3b9"));
    assert!(generated_stylesheet.contains("--palette-muted: #a597b1"));
    assert!(generated_stylesheet.contains("font-size: 18px"));
}

#[test]
fn rejects_posts_with_duplicate_generated_slugs() {
    let temporary_site = TemporarySite::create("duplicate-post-slugs");
    temporary_site.write_post(
        "2025-example.md",
        "---\ndate: Thu, 27 Mar 2025 08:00:00 +0300\n---\n\n# Earlier example\n",
    );
    temporary_site.write_post(
        "2026-example.md",
        "---\ndate: Fri, 27 Mar 2026 08:00:00 +0300\n---\n\n# Later example\n",
    );

    let generation_output = temporary_site.run_generator();

    assert!(!generation_output.status.success());
    assert!(
        String::from_utf8_lossy(&generation_output.stderr)
            .contains("duplicate post slug 'example'")
    );
}

#[test]
fn rejects_posts_without_publication_dates() {
    let temporary_site = TemporarySite::create("missing-publication-date");
    temporary_site.write_post("missing-date.md", "---\n{}\n---\n\n# Missing date\n");

    let generation_output = temporary_site.run_generator();

    assert!(!generation_output.status.success());
    assert!(
        String::from_utf8_lossy(&generation_output.stderr).contains("missing required date field")
    );
}

#[test]
fn rejects_posts_with_invalid_publication_dates() {
    let temporary_site = TemporarySite::create("invalid-publication-date");
    temporary_site.write_post(
        "invalid-date.md",
        "---\ndate: Mon, 30 Feb 2026 09:00:00 +0300\n---\n\n# Invalid date\n",
    );

    let generation_output = temporary_site.run_generator();

    assert!(!generation_output.status.success());
    assert!(
        String::from_utf8_lossy(&generation_output.stderr)
            .contains("invalid publication timestamp")
    );
}

#[test]
fn panics_for_posts_without_titles() {
    let temporary_site = TemporarySite::create("missing-post-title");
    temporary_site.write_post(
        "missing-title.md",
        "---\ndate: Tue, 31 Mar 2026 14:30:00 +0300\n---\n\nA post without a heading.\n",
    );

    let generation_output = temporary_site.run_generator();

    assert_eq!(generation_output.status.code(), Some(101));
    assert!(String::from_utf8_lossy(&generation_output.stderr).contains("missing-title.md"));
}
