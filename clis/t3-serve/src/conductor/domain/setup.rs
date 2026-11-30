use serde_json::Value;

pub struct CheckoutScript<'a> {
    resource: &'a str,
    prefix: &'a str,
    header: &'a str,
    cd: &'a str,
    delimiter: &'a str,
    pub path: &'a str,
    pub branch: &'a str,
    pub head: &'a str,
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
        let (path, tail) = lines
            .next()?
            .strip_prefix("git worktree add '")?
            .split_once("' -b '")?;
        let (branch, head) = tail.split_once("' '")?;
        let head = head.strip_suffix('\'')?;
        if !path.starts_with('/')
            || path.contains('\'')
            || branch.is_empty()
            || branch.contains('\'')
            || !matches!(head.len(), 40 | 64)
            || !head.bytes().all(|byte| byte.is_ascii_hexdigit())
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

    pub fn verify_checkout(&self, invoke: &Value) -> Value {
        let Self {
            cd,
            delimiter,
            path,
            branch,
            head,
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
        frame
    }
}
