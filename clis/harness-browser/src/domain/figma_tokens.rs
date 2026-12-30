//! The code's numeric design tokens as Figma variables: which collection each group fills and what a value is called
//! there. Nothing here reads a file or talks to Figma.
use serde_json::{json, Value};

/// A group of the token source and the variable collection it fills.
pub(crate) struct Kind {
    pub(crate) group: &'static str,
    pub(crate) collection: &'static str,
    pub(crate) prefix: &'static str,
    pub(crate) scopes: &'static [&'static str],
}

pub(crate) const SPACE: Kind = Kind { group: "space", collection: "Space", prefix: "space", scopes: &["GAP", "WIDTH_HEIGHT"] };
pub(crate) const RADIUS: Kind = Kind { group: "radius", collection: "Radius", prefix: "radius", scopes: &["CORNER_RADIUS"] };
pub(crate) const FONT_SIZE: Kind = Kind { group: "size", collection: "Font size", prefix: "font-size", scopes: &["FONT_SIZE"] };
pub(crate) const KINDS: [&Kind; 3] = [&SPACE, &RADIUS, &FONT_SIZE];

/// Every token of the three groups, in the order the source declares them.
pub(crate) struct Tokens(Vec<(&'static Kind, Vec<(String, f64)>)>);

/// A token's key as a variable name: Figma takes no full stop in one.
fn variable(kind: &Kind, key: &str) -> String {
    format!("{}/{}", kind.prefix, key.replace('.', "_"))
}

impl Tokens {
    /// Reads `<group>: { <key>: <number>, … }` for each group out of the token source, a file of literals.
    pub(crate) fn read(source: &str) -> Result<Self, String> {
        let entry = regex::Regex::new(r"(?m)^\s*(?:'([^']+)'|([\w.]+)):\s*(-?\d+(?:\.\d+)?),?\s*$").expect("a fixed pattern");
        let mut all = Vec::new();
        for kind in KINDS {
            let opening = regex::Regex::new(&format!(r"(?m)^\s*{}:\s*\{{\s*$", kind.group)).expect("a fixed pattern");
            let body = opening.find(source).and_then(|found| source[found.end()..].split_once('}')).map(|(body, _)| body);
            let body = body.ok_or_else(|| format!("the token source declares no `{}: {{ … }}`", kind.group))?;
            let tokens: Vec<(String, f64)> = entry.captures_iter(body).filter_map(|found| Some((found.get(1).or(found.get(2))?.as_str().to_string(), found[3].parse().ok()?))).collect();
            if tokens.is_empty() {
                return Err(format!("the token source's `{}` holds no `<key>: <number>`", kind.group));
            }
            all.push((kind, tokens));
        }
        Ok(Tokens(all))
    }

    /// What the script is given: each collection with its variables by name and value.
    pub(crate) fn data(&self) -> Value {
        let group = |(kind, tokens): &(&Kind, Vec<(String, f64)>)| {
            let named: Vec<Value> = tokens.iter().map(|(key, value)| json!([variable(kind, key), value])).collect();
            json!({ "collection": kind.collection, "use": kind.group, "scopes": kind.scopes, "tokens": named })
        };
        Value::Array(self.0.iter().map(group).collect())
    }

    /// The variable that holds a value, as `<collection>/<name>`: the first the source declares when several do.
    pub(crate) fn named(&self, kind: &Kind, value: f64) -> Option<String> {
        let (_, tokens) = self.0.iter().find(|(held, _)| held.group == kind.group)?;
        tokens.iter().find(|(_, held)| (held - value).abs() < 0.005).map(|(key, _)| format!("{}/{}", kind.collection, variable(kind, key)))
    }

    pub(crate) fn count(&self) -> usize {
        self.0.iter().map(|(_, tokens)| tokens.len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "export const tokens = {\n  space: {\n    0: 0,\n    0.5: 2,\n    4: 16,\n    'bottom-safe': 120,\n  } as const,\n  size: {\n    '2xs': 10,\n    sm: 13,\n  } as const,\n  radius: {\n    lg: 12,\n    nav: 12,\n  } as const,\n  zIndex: {\n    base: 0,\n  } as const,\n} as const;\n";

    #[test]
    fn given_the_token_source_when_read_then_each_group_names_its_variables_in_the_declared_order() {
        // Given a token source with a fractional key, a quoted key, two radii of one value and a group that is no variable
        // When it is read
        let tokens = Tokens::read(SOURCE).unwrap();

        // Then the three groups come back as collections, a full stop in a key written as an underscore
        assert_eq!(tokens.data(), json!([
            { "collection": "Space", "use": "space", "scopes": ["GAP", "WIDTH_HEIGHT"], "tokens": [["space/0", 0.0], ["space/0_5", 2.0], ["space/4", 16.0], ["space/bottom-safe", 120.0]] },
            { "collection": "Radius", "use": "radius", "scopes": ["CORNER_RADIUS"], "tokens": [["radius/lg", 12.0], ["radius/nav", 12.0]] },
            { "collection": "Font size", "use": "size", "scopes": ["FONT_SIZE"], "tokens": [["font-size/2xs", 10.0], ["font-size/sm", 13.0]] },
        ]));
        assert_eq!(tokens.count(), 8);
        // And a value is called by the first token that holds it, or by none
        assert_eq!(tokens.named(&RADIUS, 12.0).as_deref(), Some("Radius/radius/lg"));
        assert_eq!(tokens.named(&SPACE, 2.0).as_deref(), Some("Space/space/0_5"));
        assert_eq!(tokens.named(&SPACE, 3.0), None);
    }

    #[test]
    fn given_a_source_without_a_group_when_read_then_the_missing_group_is_named() {
        // Given a source that declares no radius
        let source = SOURCE.replace("radius", "corners");
        // When it is read, then the error names the group
        assert_eq!(Tokens::read(&source).err().as_deref(), Some("the token source declares no `radius: { … }`"));
    }
}
