use askama::Template;
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd, html};
use serde::Deserialize;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::sync::LazyLock;
use syntect::{
    highlighting::{Theme, ThemeSet},
    html::highlighted_html_for_string,
    parsing::SyntaxSet,
};

fn main() -> io::Result<()> {
    match fs::remove_dir_all("output") {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }?;
    copy_dir("static", "output/static")?;

    let home = home_page(fs::read_to_string("content/index.md")?);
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

    let posts = get_posts()?;
    for post in &posts {
        let page = post_page(post);
        let directory = format!("output/posts/{}", post.file_stem);
        fs::create_dir_all(&directory)?;
        fs::write(format!("{directory}/index.html"), page)?;
    }

    fs::write("output/posts/index.html", posts_page(&posts))?;
    fs::write("output/rss.xml", posts_xml(&posts))?;

    Ok(())
}

#[derive(Template)]
#[template(path = "base.html")]
struct BasePage {
    title: String,
    content: String,
}

#[derive(Deserialize)]
struct BaseFront {
    title: String,
}

fn base_page(text: String) -> String {
    let (front, body) = markdown_frontmatter::parse::<BaseFront>(&text).unwrap();
    let content = markdown_to_html(body);

    let page = BasePage {
        title: front.title,
        content,
    };
    page.render().unwrap()
}

#[derive(Template)]
#[template(path = "home.html")]
struct HomePage {
    title: String,
    content: String,
}

fn home_page(text: String) -> String {
    let (front, body) = markdown_frontmatter::parse::<BaseFront>(&text).unwrap();
    let content = markdown_to_html(body);

    let page = HomePage {
        title: front.title,
        content,
    };
    page.render().unwrap()
}

#[derive(Template)]
#[template(path = "post.html")]
struct PostPage {
    title: String,
    date: String,
    image: Option<String>,
    content: String,
    next: Option<BasicPostInfo>,
    previous: Option<BasicPostInfo>,
}

#[derive(Clone)]
struct BasicPostInfo {
    file_stem: String,
    title: String,
}

struct Post {
    file_stem: String,
    title: String,
    description: String,
    date: String,
    image: Option<String>,
    content: String,
    next: Option<BasicPostInfo>,
    previous: Option<BasicPostInfo>,
}

fn post_page(post: &Post) -> String {
    let content = markdown_to_html(&post.content);

    let page = PostPage {
        title: post.title.clone(),
        date: post.date.clone(),
        image: post.image.clone(),
        content,
        next: post.next.clone(),
        previous: post.previous.clone(),
    };
    page.render().unwrap()
}

#[derive(Deserialize)]
struct PostFront {
    title: String,
    description: String,
    date: String,
    image: Option<String>,
}

fn get_posts() -> io::Result<Vec<Post>> {
    let mut posts = Vec::new();

    for entry in fs::read_dir("content/posts")? {
        let entry = entry?;
        let path = entry.path();
        let is_markdown = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("md"));
        if entry.file_type()?.is_file() && is_markdown {
            let contents = fs::read_to_string(entry.path())?;
            let (front, body) = markdown_frontmatter::parse::<PostFront>(&contents).unwrap();
            let post = Post {
                file_stem: path.file_stem().unwrap().to_string_lossy().to_string(),
                title: front.title,
                description: front.description,
                date: front.date,
                image: front.image,
                content: body.to_string(),
                next: None,
                previous: None,
            };
            posts.push(post);
        }
    }

    posts.sort_by(|a, b| b.date.cmp(&a.date));

    posts[0].previous = Some(BasicPostInfo {
        file_stem: posts[1].file_stem.clone(),
        title: posts[1].title.clone(),
    });
    for i in 1..posts.len() - 1 {
        posts[i].next = Some(BasicPostInfo {
            file_stem: posts[i - 1].file_stem.clone(),
            title: posts[i - 1].title.clone(),
        });
        posts[i].previous = Some(BasicPostInfo {
            file_stem: posts[i + 1].file_stem.clone(),
            title: posts[i + 1].title.clone(),
        });
    }
    let last_index = posts.len() - 1;
    posts[last_index].next = Some(BasicPostInfo {
        file_stem: posts[last_index - 1].file_stem.clone(),
        title: posts[last_index - 1].title.clone(),
    });

    Ok(posts)
}

#[derive(Template)]
#[template(path = "posts.html")]
struct PostsPage<'a> {
    title: String,
    posts: &'a Vec<Post>,
}

fn posts_page(posts: &Vec<Post>) -> String {
    let page = PostsPage {
        title: "Posts".to_string(),
        posts,
    };
    page.render().unwrap()
}

struct PostRssInfo {
    file_stem: String,
    title: String,
    date: String,
    content: String,
}

#[derive(Template)]
#[template(path = "rss.xml")]
struct PostsXml {
    posts: Vec<PostRssInfo>,
}

fn posts_xml(posts: &Vec<Post>) -> String {
    let mut posts_info = Vec::new();
    for post in posts {
        let mut content = String::new();
        let parser = Parser::new_ext(&post.content, Options::all());
        html::push_html(&mut content, parser);
        let post_info = PostRssInfo {
            file_stem: post.file_stem.clone(),
            title: post.title.clone(),
            date: post.date.clone(),
            content,
        };
        posts_info.push(post_info);
    }

    let xml = PostsXml { posts: posts_info };
    xml.render().unwrap()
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

// https://bandarra.me/posts/Rust-Markdown-Syntax-Highlighting-A-Practical-Guide
pub fn markdown_to_html(markdown: &str) -> String {
    static SYNTAX_SET: LazyLock<SyntaxSet> = LazyLock::new(SyntaxSet::load_defaults_newlines);
    static THEME: LazyLock<Theme> =
        LazyLock::new(|| ThemeSet::get_theme("Dracula.tmTheme").unwrap());

    let mut sr = SYNTAX_SET.find_syntax_plain_text();
    let mut code = String::new();
    let mut code_block = false;
    let parser = Parser::new(markdown).filter_map(|event| match event {
        Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(lang))) => {
            let lang = lang.trim();
            sr = SYNTAX_SET
                .find_syntax_by_token(lang)
                .unwrap_or_else(|| SYNTAX_SET.find_syntax_plain_text());
            code_block = true;
            None
        }
        Event::End(TagEnd::CodeBlock) => {
            let html =
                highlighted_html_for_string(&code, &SYNTAX_SET, sr, &THEME).unwrap_or(code.clone());
            code.clear();
            code_block = false;
            Some(Event::Html(html.into()))
        }

        Event::Text(t) => {
            if code_block {
                code.push_str(&t);
                return None;
            }
            Some(Event::Text(t))
        }
        _ => Some(event),
    });
    let mut html_output = String::new();
    pulldown_cmark::html::push_html(&mut html_output, parser);
    html_output
}
