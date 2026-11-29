use askama::Template;
use pulldown_cmark::{Options, Parser, html};
use serde::Deserialize;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

fn main() -> io::Result<()> {
    match fs::remove_dir_all("output") {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }?;
    copy_dir("static", "output/static")?;

    let home = base_page(fs::read_to_string("content/index.md")?);
    fs::write("output/index.html", home)?;

    for entry in fs::read_dir("content")? {
        let entry = entry?;
        let path = entry.path();
        let is_markdown = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("md"));
        if entry.file_type()?.is_file() && is_markdown && path.file_name().unwrap() != "index.md" {
            let page = base_page(fs::read_to_string(entry.path())?);
            let directory = format!("output/{}", path.file_stem().unwrap().to_string_lossy());
            fs::create_dir(&directory)?;
            fs::write(format!("{directory}/index.html"), page)?;
        }
    }

    Ok(())
}

#[derive(Template)]
#[template(path = "base.html")]
struct BasePage {
    title: String,
    content: String,
}

#[derive(Deserialize)]
struct BasePageFront {
    title: String,
}

fn base_page(text: String) -> String {
    let (front, body) = markdown_frontmatter::parse::<BasePageFront>(&text).unwrap();
    let parser = Parser::new_ext(body, Options::all());
    let mut content = String::new();
    html::push_html(&mut content, parser);

    let page = BasePage {
        title: front.title,
        content,
    };
    page.render().unwrap()
}

// https://stackoverflow.com/a/65192210
fn copy_dir(src: impl AsRef<Path>, dst: impl AsRef<Path>) -> io::Result<()> {
    fs::create_dir_all(&dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir(entry.path(), dst.as_ref().join(entry.file_name()))?;
        } else {
            fs::copy(entry.path(), dst.as_ref().join(entry.file_name()))?;
        }
    }
    Ok(())
}
