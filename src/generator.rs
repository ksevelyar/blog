use std::collections::HashSet;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use jiff::Zoned;

use crate::error::{AppError, Result};
use crate::posts::{Post, contains_captcha, parse, render_to_html};
use crate::rss;
use crate::wasm_components::{WasmComponent, build_captcha_component};

pub fn generate_site(source_path: &Path, output_path: &Path, public_site_url: &str) -> Result<()> {
    let source_path = fs::canonicalize(source_path).map_err(|error| {
        AppError::Configuration(format!(
            "failed to locate post source {}: {error}",
            source_path.display()
        ))
    })?;
    let posts = discover_posts(&source_path)?;
    let captcha_component = if posts.iter().any(contains_captcha) {
        Some(build_captcha_component()?)
    } else {
        None
    };

    write_site(
        &source_path,
        output_path,
        &posts,
        captcha_component.as_ref(),
        public_site_url,
    )
}

fn discover_posts(source_path: &Path) -> Result<Vec<Post>> {
    if !source_path.is_dir() {
        return Err(AppError::Source(format!(
            "post source directory does not exist: {}",
            source_path.display()
        )));
    }

    let mut markdown_paths = Vec::new();
    collect_markdown_paths(source_path, &mut markdown_paths)?;
    markdown_paths.sort();

    let mut posts = markdown_paths
        .into_iter()
        .map(|path| parse(&path))
        .collect::<Result<Vec<_>>>()?;
    posts.sort_by(|left, right| {
        right
            .publication_timestamp
            .cmp(&left.publication_timestamp)
            .then_with(|| left.slug.cmp(&right.slug))
    });

    let mut used_slugs = HashSet::new();
    for post in &posts {
        if !used_slugs.insert(post.slug.clone()) {
            return Err(AppError::Post(format!(
                "duplicate post slug '{}' from {}",
                post.slug,
                post.source_path.display()
            )));
        }
    }

    Ok(posts)
}

fn collect_markdown_paths(directory: &Path, markdown_paths: &mut Vec<PathBuf>) -> Result<()> {
    let entries = fs::read_dir(directory).map_err(|error| {
        AppError::Source(format!(
            "failed to read directory {}: {error}",
            directory.display()
        ))
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            AppError::Source(format!(
                "failed to read an entry in {}: {error}",
                directory.display()
            ))
        })?;
        let entry_path = entry.path();
        let entry_type = entry.file_type().map_err(|error| {
            AppError::Source(format!(
                "failed to inspect source path {}: {error}",
                entry_path.display()
            ))
        })?;

        if entry_type.is_dir() {
            collect_markdown_paths(&entry_path, markdown_paths)?;
        } else if entry_type.is_file()
            && entry_path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
        {
            markdown_paths.push(entry_path);
        }
    }

    Ok(())
}

fn write_site(
    source_path: &Path,
    output_path: &Path,
    posts: &[Post],
    captcha_component: Option<&WasmComponent>,
    public_site_url: &str,
) -> Result<()> {
    clear_output_directory(output_path)?;
    fs::create_dir_all(output_path).map_err(|error| {
        AppError::Output(format!(
            "failed to create output directory {}: {error}",
            output_path.display()
        ))
    })?;
    let assets_dir = source_path.parent().unwrap_or(source_path).join("assets");
    let output_assets_dir = output_path.join("assets");
    copy_assets(&assets_dir, &output_assets_dir)?;
    let template_path = assets_dir.join("index.html");
    let template = fs::read_to_string(&template_path).map_err(|error| {
        AppError::Source(format!(
            "failed to read index template {}: {error}",
            template_path.display()
        ))
    })?;

    for post in posts {
        write_post_page(output_path, &template_path, &template, post)?;
    }
    write_post_index(output_path, &template_path, &template, posts)?;
    rss::write(output_path, public_site_url, posts)?;

    if let Some(component) = captcha_component {
        let output = output_path.join("assets/wasm/captcha");
        fs::create_dir_all(&output).map_err(|error| AppError::Output(error.to_string()))?;
        fs::copy(
            &component.javascript_bindings_path,
            output.join("captcha.js"),
        )
        .map_err(|error| AppError::Output(error.to_string()))?;
        fs::copy(&component.wasm_binary_path, output.join("captcha_bg.wasm"))
            .map_err(|error| AppError::Output(error.to_string()))?;
    }

    Ok(())
}

fn clear_output_directory(output_path: &Path) -> Result<()> {
    if output_path.is_dir() {
        fs::remove_dir_all(output_path).map_err(|error| {
            AppError::Output(format!(
                "failed to clear output directory {}: {error}",
                output_path.display()
            ))
        })?;
    } else if output_path.exists() {
        fs::remove_file(output_path).map_err(|error| {
            AppError::Output(format!(
                "failed to clear output path {}: {error}",
                output_path.display()
            ))
        })?;
    }
    Ok(())
}

fn copy_assets(assets_dir: &Path, output_assets_dir: &Path) -> Result<()> {
    if !assets_dir.is_dir() {
        return Ok(());
    }

    fs::create_dir_all(output_assets_dir).map_err(|error| {
        AppError::Output(format!(
            "failed to create assets output directory {}: {error}",
            output_assets_dir.display()
        ))
    })?;
    copy_directory_contents(
        assets_dir,
        output_assets_dir,
        &assets_dir.join("index.html"),
    )
}

fn copy_directory_contents(
    source_dir: &Path,
    output_dir: &Path,
    template_path: &Path,
) -> Result<()> {
    let entries = fs::read_dir(source_dir).map_err(|error| {
        AppError::Source(format!(
            "failed to read assets directory {}: {error}",
            source_dir.display()
        ))
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            AppError::Source(format!(
                "failed to read an entry in {}: {error}",
                source_dir.display()
            ))
        })?;
        let source_entry = entry.path();
        let output_entry = output_dir.join(entry.file_name());
        let entry_type = entry.file_type().map_err(|error| {
            AppError::Source(format!(
                "failed to inspect asset {}: {error}",
                source_entry.display()
            ))
        })?;

        if entry_type.is_dir() {
            fs::create_dir_all(&output_entry).map_err(|error| {
                AppError::Output(format!(
                    "failed to create assets output directory {}: {error}",
                    output_entry.display()
                ))
            })?;
            copy_directory_contents(&source_entry, &output_entry, template_path)?;
        } else if entry_type.is_file() && source_entry != template_path {
            fs::copy(&source_entry, &output_entry).map_err(|error| {
                AppError::Output(format!(
                    "failed to copy asset {} to {}: {error}",
                    source_entry.display(),
                    output_entry.display()
                ))
            })?;
        }
    }

    Ok(())
}

fn write_post_page(
    output_path: &Path,
    template_path: &Path,
    template: &str,
    post: &Post,
) -> Result<()> {
    let post_dir = output_path.join(&post.slug);
    fs::create_dir_all(&post_dir).map_err(|error| {
        AppError::Output(format!(
            "failed to create post output directory {}: {error}",
            post_dir.display()
        ))
    })?;
    let post_path = post_dir.join("index.html");
    let publication_date = format_publication_timestamp(&post.publication_timestamp);
    let rendered_body = render_to_html(post);
    let post_body = insert_publication_timestamp_after_heading(&rendered_body, &publication_date);
    let captcha_bootstrap = if contains_captcha(post) {
        "<script type=\"module\" src=\"/assets/wasm/captcha/bootstrap.js\"></script>"
    } else {
        ""
    };
    let page_body = format!(
        "\n<div class=blog__content>\n<div class=post>\n{post_body}\n</div>\n</div>\n{captcha_bootstrap}\n"
    );
    write_page(&post_path, template_path, template, &post.title, &page_body)
}

fn format_publication_timestamp(publication_timestamp: &Zoned) -> String {
    publication_timestamp
        .strftime("%d.%m.%Y\u{00a0}%H:%M")
        .to_string()
}

fn insert_publication_timestamp_after_heading(
    rendered_body: &str,
    publication_date: &str,
) -> String {
    let date_element = format!("<span class=\"datetime heading__aside\">{publication_date}</span>");

    if let Some((before_heading_end, after_heading_end)) = rendered_body.split_once("</h1>") {
        format!(
            "<div class=heading>{before_heading_end}</h1>{date_element}</div>{after_heading_end}"
        )
    } else {
        format!("{date_element}\n{rendered_body}")
    }
}

fn write_post_index(
    output_path: &Path,
    template_path: &Path,
    template: &str,
    posts: &[Post],
) -> Result<()> {
    let mut post_links = String::new();
    for post in posts {
        let post_title = escape_html(&post.title);
        let publication_date = format_publication_timestamp(&post.publication_timestamp);
        writeln!(
            post_links,
            "<div class=posts__item><a class=link href=\"/{}/\">{post_title}</a><span class=datetime>{publication_date}</span></div>",
            escape_html(&post.slug)
        )
        .expect("writing to a string should succeed");
    }
    let post_list = format!(
        "\n<div class=blog__content>\n<div class=root>\n<div class=heading><h1 class=header-1>Posts</h1><a class=\"link heading__aside\" href=\"/rss.xml\">RSS</a></div>\n<div class=posts>\n{post_links}</div>\n</div>\n</div>\n"
    );
    write_page(
        &output_path.join("index.html"),
        template_path,
        template,
        "Posts",
        &post_list,
    )
}

fn write_page(
    page_path: &Path,
    template_path: &Path,
    template: &str,
    page_title: &str,
    page_body: &str,
) -> Result<()> {
    let page_title_placeholder = "{{page_title}}";
    let (before_title, after_title) =
        template.split_once(page_title_placeholder).ok_or_else(|| {
            AppError::Source(format!(
                "index template {} is missing its page-title placeholder",
                template_path.display()
            ))
        })?;
    let escaped_title = escape_html(page_title);
    let titled_template = format!("{before_title}{escaped_title}{after_title}");
    let body_closing_tag = "</body>";
    let (before_body_close, after_body_close) = titled_template
        .split_once(body_closing_tag)
        .ok_or_else(|| {
            AppError::Source(format!(
                "index template {} is missing its closing body tag",
                template_path.display()
            ))
        })?;
    let page_contents =
        format!("{before_body_close}{page_body}{body_closing_tag}{after_body_close}");
    write_file(page_path, &page_contents)
}

fn write_file(file_path: &Path, contents: &str) -> Result<()> {
    fs::write(file_path, contents).map_err(|error| {
        AppError::Output(format!(
            "failed to write output file {}: {error}",
            file_path.display()
        ))
    })
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
