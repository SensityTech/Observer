//! The NUI callbacks a resource's UI calls in other resources. A page calls a callback by posting to
//! `https://<resource>/<callback>` (Cfx.re, « NUI Callbacks »); a resource named in such an address
//! is found when it is written out, not when the page builds it (`GetParentResourceName()`).

/// The addresses' hosts a UI file writes out, lower-cased, with the line of each: hosts that hold
/// a template (`${`), and `cfx-nui-` ones, which load files rather than call callbacks, left out.
pub fn hosts(text: &str) -> Vec<(String, u32)> {
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
        let mut rest = line;
        while let Some(at) = find_ignoring_case(rest, "https://") {
            rest = &rest[at + "https://".len()..];
            let end = rest
                .find(['/', '\'', '"', '`', ' ', '?', '#', ')'])
                .unwrap_or(rest.len());
            let host = &rest[..end];
            let ends_with_slash = rest[end..].starts_with('/');
            if !ends_with_slash || host.is_empty() || host.contains("${") || host.contains(['.', ':', '@']) {
                continue;
            }
            let host = host.to_ascii_lowercase();
            if host.starts_with("cfx-nui-") {
                continue;
            }
            found.push((host, number));
        }
    }
    found
}

fn find_ignoring_case(haystack: &str, needle: &str) -> Option<usize> {
    haystack
        .as_bytes()
        .windows(needle.len())
        .position(|window| window.eq_ignore_ascii_case(needle.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resource_written_out_in_a_fetch_is_found_lower_cased() {
        let text = "fetch(`https://My-Inventory/useItem`, {\n  method: 'POST' })\n";
        assert_eq!(hosts(text), [("my-inventory".to_owned(), 1)]);
    }

    #[test]
    fn addresses_built_by_the_page_and_web_hosts_are_left_out() {
        let text = "fetch(`https://${GetParentResourceName()}/close`)\n\
                    $.post('https://cdn.jsdelivr.net/x.js')\n\
                    img.src = 'https://cfx-nui-assets/img/a.png'\n\
                    fetch('https://localhost:3000/x')\n";
        assert_eq!(hosts(text), []);
    }

    #[test]
    fn each_address_of_a_line_counts_with_its_line() {
        let text = "a\n$.post('https://phone/a'); $.post('https://bank/b')\n";
        assert_eq!(hosts(text), [("phone".to_owned(), 2), ("bank".to_owned(), 2)]);
    }

    #[test]
    fn a_host_without_a_path_is_no_callback() {
        assert_eq!(hosts("const base = 'https://phone'\n"), []);
    }
}
