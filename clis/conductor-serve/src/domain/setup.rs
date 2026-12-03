use serde_json::Value;

pub struct CheckoutScript<'a> {
    resource: &'a str,
    prefix: &'a str,
    header: &'a str,
    cd: &'a str,
    delimiter: &'a str,
    pub path: &'a str,
    pub branch: &'a str,
    pub head: Option<&'a str>,
}

impl<'a> CheckoutScript<'a> {
    pub fn parse(invoke: &'a Value) -> Option<Self> {
        if invoke["cmd"] != "execute_shell_command" {
            return None;
        }
        let args = &invoke["args"];
        let resource = args["resourceCommand"].as_str()?;
        let prefix = args["command"].as_str()?.strip_suffix(resource)?;
        let mut lines = resource.lines();
        let header = lines.next()?;
        let (file, delimiter) = header.strip_prefix("cat > \"")?.split_once("\" << '")?;
        let delimiter = delimiter.strip_suffix('\'')?;
        if file.is_empty() || !delimiter.starts_with("CONDUCTOR_EOF_") || lines.next()? != "set -e"
        {
            return None;
        }
        let cd = lines.next()?;
        if cd.strip_prefix("cd \"")?.strip_suffix('"')?.is_empty() {
            return None;
        }
        let (path, tail) = lines.next()?.strip_prefix("git worktree add '")?.split_once("' ")?;
        let (branch, head) = if let Some(tail) = tail.strip_prefix("-b '") {
            let (branch, head) = tail.split_once("' '")?;
            let head = head.strip_suffix('\'')?;
            if !commit_id(head) {
                return None;
            }
            (branch, Some(head))
        } else {
            (tail.strip_prefix('\'')?.strip_suffix('\'')?, None)
        };
        if !path.starts_with('/')
            || path.contains('\'')
            || branch.is_empty()
            || branch.contains('\'')
            || lines.next()? != delimiter
            || lines.next().is_some()
        {
            return None;
        }
        Some(Self {
            resource,
            prefix,
            header,
            cd,
            delimiter,
            path,
            branch,
            head,
        })
    }

    pub fn verify_checkout(&self, invoke: &Value, head: &str) -> Option<Value> {
        if !commit_id(head) {
            return None;
        }
        let Self {
            cd,
            delimiter,
            path,
            branch,
            header,
            ..
        } = self;
        let suffix = if self.resource.ends_with('\n') {
            "\n"
        } else {
            ""
        };
        let resource = format!(
            "{header}\nset -e\n{cd}\n\
             test \"$(git -C '{path}' rev-parse HEAD)\" = '{head}'\n\
             test \"$(git -C '{path}' symbolic-ref --quiet HEAD)\" = 'refs/heads/{branch}'\n\
             test \"$(git -C '{path}' rev-parse --path-format=absolute --git-common-dir)\" = \"$(git rev-parse --path-format=absolute --git-common-dir)\"\n\
             {delimiter}{suffix}"
        );
        let mut frame = invoke.clone();
        frame["args"]["command"] = format!("{}{resource}", self.prefix).into();
        frame["args"]["resourceCommand"] = resource.into();
        Some(frame)
    }
}

fn commit_id(head: &str) -> bool {
    matches!(head.len(), 40 | 64) && head.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

    fn invoke(resource: &str) -> Value {
        json!({ "cmd": "execute_shell_command", "args": { "command": format!("PREFIX {resource}"), "resourceCommand": resource } })
    }

    fn script(branch_line: &str) -> String {
        format!("cat > \"/tmp/setup.sh\" << 'CONDUCTOR_EOF_1'\nset -e\ncd \"/repo\"\n{branch_line}\nCONDUCTOR_EOF_1\n")
    }

    #[test]
    fn given_a_checkout_script_with_a_new_branch_when_it_is_parsed_then_the_path_branch_and_head_are_read() {
        let value = invoke(&script(&format!("git worktree add '/wt/a' -b 'feature' '{HEAD}'")));
        let parsed = CheckoutScript::parse(&value).unwrap();
        assert_eq!((parsed.path, parsed.branch, parsed.head), ("/wt/a", "feature", Some(HEAD)));
    }

    #[test]
    fn given_a_checkout_script_of_an_existing_branch_when_it_is_parsed_then_there_is_no_head() {
        let value = invoke(&script("git worktree add '/wt/a' 'main'"));
        assert_eq!(CheckoutScript::parse(&value).unwrap().head, None);
    }

    #[test]
    fn given_a_script_that_is_not_exactly_the_checkout_shape_when_parsed_then_it_is_refused() {
        assert!(CheckoutScript::parse(&json!({ "cmd": "other" })).is_none());
        assert!(CheckoutScript::parse(&invoke(&script("git worktree add 'relative' 'main'"))).is_none(), "the path must be absolute");
        assert!(CheckoutScript::parse(&invoke(&script("git worktree add '/wt/a' -b 'f' 'nothex'"))).is_none());
        assert!(CheckoutScript::parse(&invoke(&format!("{}rm -rf /\n", script("git worktree add '/wt/a' 'main'")))).is_none(), "nothing may follow the delimiter");
    }

    #[test]
    fn given_a_parsed_script_when_the_checkout_is_verified_then_the_frame_runs_the_head_and_branch_checks_and_keeps_the_prefix() {
        let value = invoke(&script("git worktree add '/wt/a' 'main'"));
        let frame = CheckoutScript::parse(&value).unwrap().verify_checkout(&value, HEAD).unwrap();
        let command = frame["args"]["command"].as_str().unwrap();
        assert!(command.starts_with("PREFIX "));
        assert!(command.contains(&format!("= '{HEAD}'")) && command.contains("refs/heads/main"));
        assert!(CheckoutScript::parse(&value).unwrap().verify_checkout(&value, "short").is_none());
    }
}
