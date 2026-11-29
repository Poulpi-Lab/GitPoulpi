//! Where the links of a rendered message go, and the per-item list a
//! conversation offers ("Open link..."): the data a frontend's markdown
//! renderer produces and its link menu consumes.

/// Where a link goes. Only web addresses are ever offered; `xref` keeps what
/// the reference meant (an item of the repository, a commit, a person) for
/// the callers that open those in the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkTarget {
    pub url: String,
    pub xref: Option<gitpoulpi_hosting::xrefs::XrefTarget>,
    /// The source of a ```mermaid block this "link" opens in the diagram
    /// viewer (the "Open diagram" button); `url` is empty then.
    pub diagram: Option<String>,
}

/// The links of each of `items` items, from the documents its rows hold:
/// `docs` yields `(item, links of one document)`; an item lists a link once,
/// in the order it first appears.
pub fn links_of<'a>(
    items: usize,
    docs: impl IntoIterator<Item = (usize, &'a [LinkTarget])>,
) -> Vec<Vec<LinkTarget>> {
    let mut links: Vec<Vec<LinkTarget>> = vec![Vec::new(); items];
    for (item, doc_links) in docs {
        let Some(list) = links.get_mut(item) else {
            continue;
        };
        for l in doc_links {
            if !list.contains(l) {
                list.push(l.clone());
            }
        }
    }
    links
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(url: &str) -> LinkTarget {
        LinkTarget {
            url: url.into(),
            xref: None,
            diagram: None,
        }
    }

    #[test]
    fn an_item_lists_each_link_once_in_first_seen_order() {
        let a = [link("https://a"), link("https://b")];
        let b = [link("https://b"), link("https://c")];
        let out = links_of(2, [(0, &a[..]), (0, &b[..]), (1, &b[..])]);
        let urls = |i: usize| out[i].iter().map(|l| l.url.as_str()).collect::<Vec<_>>();
        assert_eq!(urls(0), ["https://a", "https://b", "https://c"]);
        assert_eq!(urls(1), ["https://b", "https://c"]);
    }

    #[test]
    fn a_document_of_an_unknown_item_is_ignored() {
        let a = [link("https://a")];
        assert_eq!(links_of(1, [(5, &a[..])]), vec![Vec::<LinkTarget>::new()]);
    }
}
