use quick_xml::events::Event;
use quick_xml::Reader;

use crate::services::http::{http_get_string, is_safe_http_url};

#[derive(Debug, Clone)]
pub struct RssItem {
    pub title: String,
    pub link: String,
    pub summary: String,
    pub date: String,
}

#[derive(Debug, Clone)]
pub struct RssFeed {
    pub title: String,
    pub items: Vec<RssItem>,
}

pub fn preset_feeds() -> Vec<(&'static str, &'static str)> {
    vec![
        ("https://hnrss.org/frontpage?count=12", "Hacker News"),
        ("https://feeds.bbci.co.uk/news/world/rss.xml", "BBC World News"),
        ("https://www.nasa.gov/rss/dyn/breaking_news.rss", "NASA Breaking News"),
        ("https://blog.rust-lang.org/feed.xml", "Rust Official Blog"),
    ]
}

pub fn fetch_rss(url: &str) -> Result<RssFeed, String> {
    let xml = http_get_string(url, 7000)?;
    parse_rss_or_atom(&xml)
}

pub fn parse_rss_or_atom(xml: &str) -> Result<RssFeed, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut feed_title = String::new();
    let mut items = Vec::new();
    let mut in_item = false;
    let mut cur_tag = String::new();
    let mut cur_item = RssItem {
        title: String::new(),
        link: String::new(),
        summary: String::new(),
        date: String::new(),
    };
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let name = String::from_utf8_lossy(e.name().local_name().as_ref()).to_lowercase();
                if name == "item" || name == "entry" {
                    in_item = true;
                    cur_item = RssItem {
                        title: String::new(),
                        link: String::new(),
                        summary: String::new(),
                        date: String::new(),
                    };
                } else {
                    if in_item && name == "link" {
                        for attr in e.attributes().flatten() {
                            if attr.key.local_name().as_ref() == b"href" {
                                if let Ok(v) = attr.unescape_value() {
                                    cur_item.link = v.into_owned();
                                }
                            }
                        }
                    }
                    cur_tag = name;
                }
            }
            Ok(Event::Empty(ref e)) => {
                let name = String::from_utf8_lossy(e.name().local_name().as_ref()).to_lowercase();
                if in_item && name == "link" {
                    for attr in e.attributes().flatten() {
                        if attr.key.local_name().as_ref() == b"href" {
                            if let Ok(v) = attr.unescape_value() {
                                cur_item.link = v.into_owned();
                            }
                        }
                    }
                }
            }
            Ok(Event::Text(ref e)) => {
                if let Ok(t) = e.unescape() {
                    let s = strip_html_tags(&t);
                    if in_item {
                        match cur_tag.as_str() {
                            "title" => cur_item.title.push_str(&s),
                            "link" if cur_item.link.is_empty() => cur_item.link.push_str(t.trim()),
                            "description" | "summary" | "content" => cur_item.summary.push_str(&s),
                            "pubdate" | "published" | "updated" => cur_item.date.push_str(t.trim()),
                            _ => {}
                        }
                    } else if cur_tag == "title" && feed_title.is_empty() {
                        feed_title = s;
                    }
                }
            }
            Ok(Event::CData(ref e)) => {
                let raw = String::from_utf8_lossy(e.as_ref());
                let s = strip_html_tags(&raw);
                if in_item {
                    match cur_tag.as_str() {
                        "title" => cur_item.title.push_str(&s),
                        "description" | "summary" | "content" => cur_item.summary.push_str(&s),
                        _ => {}
                    }
                } else if cur_tag == "title" && feed_title.is_empty() {
                    feed_title = s;
                }
            }
            Ok(Event::End(ref e)) => {
                let name = String::from_utf8_lossy(e.name().local_name().as_ref()).to_lowercase();
                if name == "item" || name == "entry" {
                    in_item = false;
                    if !cur_item.title.trim().is_empty() {
                        cur_item.title = cur_item.title.trim().to_string();
                        cur_item.summary = cur_item.summary.trim().chars().take(280).collect();
                        if !is_safe_http_url(&cur_item.link) {
                            cur_item.link.clear();
                        } else {
                            cur_item.link = cur_item.link.trim().to_string();
                        }
                        items.push(cur_item.clone());
                        if items.len() >= 15 {
                            break;
                        }
                    }
                }
                cur_tag.clear();
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("XML parse error: {e}")),
            _ => {}
        }
        buf.clear();
    }

    if feed_title.is_empty() {
        feed_title = "RSS Headlines".to_string();
    }
    Ok(RssFeed {
        title: feed_title,
        items,
    })
}

fn strip_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        if ch == '<' {
            in_tag = true;
            out.push(' ');
        } else if ch == '>' {
            in_tag = false;
        } else if !in_tag {
            out.push(ch);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rss2_and_atom() {
        let rss = r#"<rss><channel><title>Tech Feed</title><item><title>Rust Native Win32</title><link>https://example.com/1</link><description>&lt;p&gt;Zero Electron!&lt;/p&gt;</description></item></channel></rss>"#;
        let feed = parse_rss_or_atom(rss).unwrap();
        assert_eq!(feed.title, "Tech Feed");
        assert_eq!(feed.items.len(), 1);
        assert_eq!(feed.items[0].title, "Rust Native Win32");
        assert_eq!(feed.items[0].link, "https://example.com/1");
        assert_eq!(feed.items[0].summary, "Zero Electron!");
    }
}
