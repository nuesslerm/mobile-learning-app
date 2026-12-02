/// Node `path.posix.normalize` for the relative and absolute paths this tool builds.
pub fn normalize(p: &str) -> String {
    let absolute = p.starts_with('/');
    let mut out: Vec<&str> = Vec::new();
    for seg in p.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if matches!(out.last(), Some(last) if *last != "..") {
                    out.pop();
                } else if !absolute {
                    out.push("..");
                }
            }
            s => out.push(s),
        }
    }
    let joined = out.join("/");
    if absolute {
        format!("/{joined}")
    } else if joined.is_empty() {
        ".".to_string()
    } else {
        joined
    }
}

pub fn join(parts: &[&str]) -> String {
    normalize(&parts.join("/"))
}

/// Node `path.relative(from, to)` for two paths relative to the same directory.
pub fn relative(from: &str, to: &str) -> String {
    let a = normalize(from);
    let b = normalize(to);
    let a: Vec<&str> = a.split('/').filter(|s| *s != ".").collect();
    let b: Vec<&str> = b.split('/').filter(|s| *s != ".").collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut parts: Vec<&str> = vec![".."; a.len() - common];
    parts.extend(&b[common..]);
    parts.join("/")
}

pub fn basename(p: &str, suffix: &str) -> String {
    let name = p.trim_end_matches('/').rsplit('/').next().unwrap_or("");
    name.strip_suffix(suffix)
        .filter(|s| !s.is_empty())
        .unwrap_or(name)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_dot_and_dotdot_segments_when_a_path_is_normalized_then_it_is_the_shortest_equal_path() {
        assert_eq!(normalize("a/./b/../c"), "a/c");
        assert_eq!(normalize("/a/../../b"), "/b");
        assert_eq!(normalize("../x/../.."), "../..");
        assert_eq!(normalize("./"), ".");
    }

    #[test]
    fn given_parts_when_they_are_joined_then_the_result_is_normalized() {
        assert_eq!(join(&["a", "b/", "../c"]), "a/c");
    }

    #[test]
    fn given_two_paths_when_the_relative_path_is_asked_then_it_climbs_to_the_common_parent() {
        assert_eq!(relative("a/b/c", "a/d"), "../../d");
        assert_eq!(relative("a", "a"), "");
    }

    #[test]
    fn given_a_suffix_when_a_basename_is_taken_then_it_is_stripped_unless_it_would_leave_nothing() {
        assert_eq!(basename("dir/file.md", ".md"), "file");
        assert_eq!(basename("dir/.md", ".md"), ".md");
        assert_eq!(basename("dir/sub/", ""), "sub");
    }
}
