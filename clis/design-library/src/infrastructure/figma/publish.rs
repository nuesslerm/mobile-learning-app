//! Publishing through Figma's own editor, the only way there is: Figma has no call for it. The editor runs in a browser
//! inside a Linux container, windowed on a screen of the container's own (Figma refuses a headless browser), so no window
//! can reach the owner's screen. Its profile, signed in once, is a volume of the container runtime, outside the repository.
use crate::application::{failed, Failure};
use crate::domain::library::publish::Change;
use harness_browser::browser::{CONTAINER_BROWSERS, CONTAINER_IMAGE};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

const BROWSER: &str = include_str!("browser.mts");
pub(super) const PROFILE: &str = "figma-student";
/// Where the container's web viewer answers on this machine during a sign-in, and on the tailnet when there is one.
const VIEW: u16 = 16080;
const LIBRARIES: [&str; 2] = ["Libraries", "Review unpublished changes"];
const DIALOG: &str = "dialog \"Publish library\"";
const DESCRIPTION: &str = "Description of changes (optional)";
const CALL: Duration = Duration::from_secs(120);
const STARTED: Duration = Duration::from_secs(300);
const LOADED: Duration = Duration::from_secs(90);
const SHOWN: Duration = Duration::from_secs(30);
const PUBLISHED: Duration = Duration::from_secs(180);
const SIGNED_IN: Duration = Duration::from_secs(1800);
const QUIT: Duration = Duration::from_secs(60);

const INSTALL: &str = "wf design publish runs where a container runtime is (OrbStack or Docker on the Mac): start it; if the first start was too slow, pull the image once that wf design publish --help names";
const SIGN_IN: &str = "sign in once: wf design publish --sign-in prints a link to the container's browser on Figma's sign-in page and waits thirty minutes for the sign-in; then run this again";
const HELD: &str = "another publish may be running, or one was cut off: docker rm -f wf-design-<profile>, then run this again";
const LOOK: &str = "look at the page yourself: wf design publish --sign-in shows the container's browser; Figma may have renamed a control this verb presses";

struct Page {
    controls: Vec<(String, String, String)>,
    texts: Vec<String>,
    outline: String,
    url: String,
}

fn texts(outline: &str) -> Vec<String> {
    let text = regex::Regex::new(r#"(?m)^\s*- statictext "(.*?)"(?: \[.*\])?$"#).expect("a fixed pattern");
    text.captures_iter(outline).map(|found| found[1].to_string()).collect()
}

impl Page {
    fn read(answer: &Value) -> Page {
        let word = |of: &Value, key: &str| of[key].as_str().unwrap_or_default().to_string();
        let controls = answer["refs"].as_array().into_iter().flatten().map(|one| (word(one, "role"), word(one, "name"), word(one, "ref"))).collect();
        let outline = word(answer, "outline");
        Page { controls, texts: texts(&outline), outline, url: word(&answer["page"], "url") }
    }

    fn control(&self, role: &str, name: &str) -> Option<&str> {
        self.controls.iter().find(|(held, named, _)| held == role && named == name).map(|(_, _, at)| at.as_str())
    }

    fn signed_out(&self) -> bool {
        self.url.contains("/login") || ["link", "button"].iter().any(|role| self.control(role, "Log in").is_some())
    }

    fn listed(&self) -> bool {
        self.outline.contains(DIALOG) && ["button \"Changes (", "button \"Unchanged ("].iter().any(|shown| self.outline.contains(shown))
    }
}

/// The changes the publish dialog lists, read from its outline: each group's names, each with how it changed.
pub(super) fn changes(outline: &str) -> Result<Vec<Change>, String> {
    let dialog = outline.split_once(DIALOG).map(|(_, rest)| rest).ok_or("the page shows no publish dialog")?;
    let Some((_, listed)) = dialog.split_once("button \"Changes (") else {
        return if dialog.contains("button \"Unchanged (") { Ok(Vec::new()) } else { Err("the publish dialog lists neither changes nor unchanged assets".into()) };
    };
    let wanted: usize = listed.split_once(" of ").and_then(|(_, rest)| rest.split_once(')')).and_then(|(count, _)| count.parse().ok()).ok_or("the publish dialog does not count its changes")?;
    let region = listed.split("button \"Unchanged (").next().unwrap_or(listed).split("button \"Cancel\"").next().unwrap_or(listed);
    let counted = regex::Regex::new(r"^\(\d+ of \d+\)$|^\d+ changed ").expect("a fixed pattern");
    let said: Vec<String> = texts(region).into_iter().filter(|text| text != "Changes" && !counted.is_match(text)).collect();
    let how = |text: &String| ["Added", "Modified", "Removed", "Changed", "Renamed", "Moved", "Deprecated"].contains(&text.as_str());
    let (mut found, mut group) = (Vec::new(), String::new());
    for (at, text) in said.iter().enumerate() {
        match said.get(at + 1) {
            _ if how(text) => {}
            Some(next) if how(next) => found.push(Change { group: group.clone(), name: text.clone(), change: next.clone() }),
            _ => group = text.clone(),
        }
    }
    if found.len() != wanted {
        return Err(format!("the publish dialog counts {wanted} changes and {} could be read: {}", found.len(), said.join(" | ")));
    }
    Ok(found)
}

/// The container runtime, and the profile the browser in it publishes from.
pub(super) struct Container {
    /// A program that stands in for the container (`WF_DESIGN_BROWSER`): it takes the address and the screen's size and
    /// speaks the browser's lines.
    stand_in: Option<PathBuf>,
    profile: String,
}

/// The browser of one visit: a line asked, a line answered.
struct Tab {
    child: RefCell<Child>,
    asks: RefCell<Option<ChildStdin>>,
    answers: Receiver<String>,
}

impl Container {
    pub(super) fn found(profile: &str) -> Container {
        Container { stand_in: std::env::var_os("WF_DESIGN_BROWSER").map(PathBuf::from), profile: profile.to_string() }
    }

    fn name(&self) -> String {
        format!("wf-design-{}", self.profile)
    }

    /// The command that runs the browser on `url`; `shown` also serves its screen to the web viewer.
    fn command(&self, url: &str, shown: bool) -> Command {
        let (width, height) = if shown { ("760", "1100") } else { ("1600", "1200") };
        let Some(stand_in) = &self.stand_in else {
            let mut docker = Command::new("docker");
            docker.args(["run", "--rm", "-i", "--ipc=host", "--name", &self.name(), "-v", &format!("{}:/profile", self.name()), "-e", "WF_BROWSER_JS", "-e", &format!("BROWSERS={CONTAINER_BROWSERS}")]).env("WF_BROWSER_JS", BROWSER);
            if shown {
                docker.args(["-e", "VIEW=6080", "-p", &format!("127.0.0.1:{VIEW}:6080")]);
            }
            docker.args([CONTAINER_IMAGE, "sh", "-c", r#"printf %s "$WF_BROWSER_JS" > /browser.mts && exec node /browser.mts "$@""#, "sh", url, width, height]);
            return docker;
        };
        let mut program = Command::new(stand_in);
        program.args([url, width, height]).env("WF_DESIGN_PROFILE", &self.profile);
        if shown {
            program.env("VIEW", "6080");
        }
        program
    }

    fn open(&self, url: &str, shown: bool) -> Result<Tab, Failure> {
        let mut child = waits::spawn(self.command(url, shown).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())).map_err(|e| failed(format!("cannot start the container's browser: {e}"), INSTALL))?;
        let (asks, said) = (child.stdin.take().expect("a piped stdin"), child.stdout.take().expect("a piped stdout"));
        let (tell, answers) = channel();
        std::thread::spawn(move || BufReader::new(said).lines().map_while(Result::ok).try_for_each(|line| tell.send(line)));
        let tab = Tab { child: RefCell::new(child), asks: RefCell::new(Some(asks)), answers };
        match tab.answer(STARTED) {
            Ok(ready) if ready["ready"] == json!(true) => Ok(tab),
            Ok(refused) => Err(failed(format!("the container's browser did not start: {}", refused["error"].as_str().unwrap_or("it gave no reason")), INSTALL)),
            Err(why) => {
                let mut said = String::new();
                let _ = tab.child.borrow_mut().kill();
                if let Some(mut errors) = tab.child.borrow_mut().stderr.take() {
                    let _ = std::io::Read::read_to_string(&mut errors, &mut said);
                }
                let held = said.contains("is already in use");
                Err(failed(format!("the container's browser did not start: {why} {}", said.trim()), if held { HELD } else { INSTALL }))
            }
        }
    }

    /// `work` on the browser opened on `url`. Whatever comes of it, the browser is quit, which saves its sign-in.
    fn visit<T>(&self, url: &str, shown: bool, work: impl FnOnce(&Tab) -> Result<T, Failure>) -> Result<T, Failure> {
        let tab = self.open(url, shown)?;
        let done = work(&tab);
        let quit = tab.quit();
        done.and_then(|done| quit.map(|()| done))
    }

    /// The address the owner opens to see the container's browser: over the tailnet when this machine is on one, so a
    /// phone reaches it, else on this machine alone. `true` when the tailnet serves it and has to stop after.
    fn link(&self) -> (String, bool) {
        let seen = "/vnc.html?autoconnect=1&resize=scale";
        let local = (format!("http://127.0.0.1:{VIEW}{seen}"), false);
        if self.stand_in.is_some() {
            return local;
        }
        let status = waits::output(Command::new("tailscale").args(["status", "--json"]), CALL).ok().and_then(|ran| serde_json::from_slice::<Value>(&ran.stdout).ok());
        let Some(name) = status.as_ref().and_then(|status| status["Self"]["DNSName"].as_str()).map(|name| name.trim_end_matches('.').to_string()).filter(|name| !name.is_empty()) else { return local };
        let served = waits::output(Command::new("tailscale").args(["serve", "--bg", &format!("--https={VIEW}"), &format!("http://127.0.0.1:{VIEW}")]), CALL).is_ok_and(|ran| ran.status.success());
        if served { (format!("https://{name}:{VIEW}{seen}"), true) } else { local }
    }
}

impl Tab {
    fn answer(&self, within: Duration) -> Result<Value, String> {
        let line = self.answers.recv_timeout(within).map_err(|_| format!("no answer within {} s.", within.as_secs()))?;
        serde_json::from_str(&line).map_err(|_| format!("it answered {line}"))
    }

    fn call(&self, tool: &str, args: Value) -> Result<Value, Failure> {
        let line = json!({ "tool": tool, "args": args });
        let asked = self.asks.borrow_mut().as_mut().map_or(Err("it was quit".to_string()), |asks| writeln!(asks, "{line}").map_err(|e| e.to_string()));
        let answer = asked.and_then(|()| self.answer(CALL)).map_err(|why| failed(format!("the container's browser did not answer {tool}: {why}"), HELD))?;
        if answer["ok"] != json!(true) {
            return Err(failed(format!("the container's browser refused {tool}: {}", answer["error"].as_str().unwrap_or_default()), LOOK));
        }
        Ok(answer["result"].clone())
    }

    fn page(&self) -> Result<Page, Failure> {
        Ok(Page::read(&self.call("state", json!({}))?))
    }

    fn until(&self, what: &str, within: Duration, met: impl Fn(&Page) -> bool) -> Result<Page, Failure> {
        let read = || match self.page() {
            Ok(page) => met(&page).then_some(Ok(page)),
            Err(failure) => Some(Err(failure)),
        };
        waits::wait_until(what, within, read).map_err(|missed| failed(missed.to_string(), LOOK))?
    }

    fn press(&self, page: &Page, role: &str, name: &str) -> Result<(), Failure> {
        let at = page.control(role, name).ok_or_else(|| failed(format!("the page has no {role} named {name}"), LOOK))?;
        self.call("click", json!({ "ref": at })).map(|_| ())
    }

    /// Quits the browser through itself, so it saves its cookies, and waits until the container is gone.
    fn quit(&self) -> Result<(), Failure> {
        let asked = self.call("quit", json!({}));
        drop(self.asks.borrow_mut().take());
        let gone = waits::wait_until("the container's browser to quit", QUIT, || self.child.borrow_mut().try_wait().ok().flatten().map(|_| ()));
        if gone.is_err() {
            let _ = self.child.borrow_mut().kill();
        }
        asked.map(|_| ())
    }

    /// The publish dialog with its changes listed, reached from the editor through Assets and the libraries.
    fn dialog(&self) -> Result<Page, Failure> {
        let mut page = self.until("the Figma editor to load", LOADED, |page| page.control("button", "Assets").is_some() || page.signed_out())?;
        if page.signed_out() {
            return Err(failed("Figma is signed out in the container's browser", SIGN_IN));
        }
        if page.control("button", "Publish this file").is_none() {
            let libraries = |page: &Page| LIBRARIES.into_iter().find(|named| page.control("button", named).is_some());
            if libraries(&page).is_none() {
                self.press(&page, "button", "Assets")?;
                page = self.until("the libraries button to show", SHOWN, |page| libraries(page).is_some())?;
            }
            let named = libraries(&page).ok_or_else(|| failed("the assets panel has no libraries button", LOOK))?;
            self.press(&page, "button", named)?;
            page = self.until("the Publish this file button to show", SHOWN, |page| page.control("button", "Publish this file").is_some())?;
        }
        self.press(&page, "button", "Publish this file")?;
        self.until("the publish dialog to list its changes", SHOWN, Page::listed)
    }

    /// The entry the version history holds that opens as `said` does.
    fn entry(&self, said: &str) -> Result<String, Failure> {
        let head: String = said.chars().take(40).collect();
        let page = self.page()?;
        self.press(&page, "button", "Edit file menu")?;
        let menu = self.until("the file menu to open", SHOWN, |page| page.control("menuitem", "Show version history").is_some())?;
        self.press(&menu, "menuitem", "Show version history")?;
        let listed = self.until("the version history to list the publish", PUBLISHED, |page| page.texts.iter().any(|text| text.starts_with(&head)));
        let listed = listed.map_err(|failure| failed(format!("Publish was pressed, but the history shows no entry that opens with {head}: {}", failure.error), LOOK))?;
        Ok(listed.texts.into_iter().find(|text| text.starts_with(&head)).unwrap_or_default())
    }
}

fn address(file: &str) -> String {
    format!("https://www.figma.com/design/{file}")
}

pub(super) fn unpublished(container: &Container, file: &str) -> Result<Vec<Change>, Failure> {
    container.visit(&address(file), false, |tab| {
        let dialog = tab.dialog()?;
        let found = changes(&dialog.outline).map_err(|e| failed(e, LOOK))?;
        tab.press(&dialog, "button", "Cancel")?;
        Ok(found)
    })
}

pub(super) fn publish(container: &Container, file: &str, describe: &dyn Fn(&[Change]) -> String) -> Result<(Vec<Change>, Option<String>), Failure> {
    container.visit(&address(file), false, |tab| {
        let dialog = tab.dialog()?;
        let found = changes(&dialog.outline).map_err(|e| failed(e, LOOK))?;
        if found.is_empty() {
            tab.press(&dialog, "button", "Cancel")?;
            return Ok((found, None));
        }
        let said = describe(&found);
        let field = dialog.control("textbox", DESCRIPTION).ok_or_else(|| failed("the publish dialog has no description field", LOOK))?;
        tab.call("type", json!({ "ref": field, "text": said }))?;
        tab.press(&tab.page()?, "button", "Publish")?;
        tab.until("the publish to finish", PUBLISHED, |page| !page.outline.contains(DIALOG) && !page.texts.iter().any(|text| text == "Publishing library"))?;
        let entry = tab.entry(&said)?;
        Ok((found, Some(entry)))
    })
}

/// Shows the container's browser on Figma's sign-in page through a web viewer, says where, and waits until Figma is
/// signed in there; answers the profile that now holds the sign-in.
pub(super) fn sign_in(container: &Container) -> Result<String, Failure> {
    container.visit("https://www.figma.com/login", true, |tab| {
        let (link, served) = container.link();
        eprintln!("wf design publish: sign in to Figma at {link}");
        let at_home = |at: Value| at["urls"].as_array().is_some_and(|urls| urls.iter().filter_map(Value::as_str).any(|url| url.starts_with("https://www.figma.com/files")));
        // Asked for the tabs' addresses alone: nothing is attached to the page while its owner signs in.
        let signed_in = waits::wait_until("Figma to be signed in, in the container's browser", SIGNED_IN, || tab.call("where", json!({})).ok().filter(|at| at_home(at.clone())).map(|_| ()));
        if served {
            let _ = waits::output(Command::new("tailscale").args(["serve", &format!("--https={VIEW}"), "off"]), CALL);
        }
        signed_in.map_err(|missed| failed(missed.to_string(), SIGN_IN))?;
        Ok(container.profile.clone())
    })
}

#[cfg(test)]
mod tests {
    use super::changes;
    use crate::domain::library::publish::Change;

    fn outline(lines: &[&str]) -> String {
        let head = ["- generic", "    - dialog \"Publish library\" [focusable=true,focused=true]", "- heading \"Publish library\"", "- statictext \"Publish library\"", "- textbox \"Description of changes (optional)\" [editable=\"plaintext\",focusable=true,required=false]"];
        let tail = ["- button \"Cancel\" [focusable=true]", "- statictext \"Cancel\"", "- button \"Publish\" [focusable=true]", "- statictext \"Publish\""];
        [&head[..], lines, &tail[..]].concat().join("\n")
    }

    fn change(group: &str, name: &str, change: &str) -> Change {
        Change { group: group.into(), name: name.into(), change: change.into() }
    }

    #[test]
    fn given_the_dialog_figma_shows_for_three_new_collections_and_a_changed_component_when_it_is_read_then_each_change_has_its_group_and_how_it_changed() {
        // Given the outline of Figma's publish dialog, as the driver read it on 2026-12-31, with a component group added
        let shown = outline(&[
            "- button \"Changes (4 of 4)\" [focusable=true]", "- image", "- labeltext", "- statictext \"Changes\"", "- statictext \"(4 of 4)\"",
            "- statictext \"Components\"", "  - generic", "  - statictext \"CompactHeader\"", "- statictext \"Modified\"",
            "- statictext \"Variable collections\"", "  - generic", "    - labeltext", "- image", "  - statictext \"Font size\"", "- statictext \"15 changed variables\"", "- statictext \"Added\"", "- button \"See variables\" [focusable=true]",
            "  - statictext \"Radius\"", "- statictext \"8 changed variables\"", "- statictext \"Added\"", "- button \"See variables\" [focusable=true]",
            "  - statictext \"Space\"", "- statictext \"57 changed variables\"", "- statictext \"Added\"", "- button \"See variables\" [focusable=true]",
            "- button \"Unchanged (2)\" [focusable=true]", "- statictext \"Unchanged\"", "- statictext \"(2)\"",
        ]);

        // When its changes are read
        let read = changes(&shown).unwrap();

        // Then the four changes come with their groups, and the counts and section labels are no changes
        assert_eq!(read, [change("Components", "CompactHeader", "Modified"), change("Variable collections", "Font size", "Added"), change("Variable collections", "Radius", "Added"), change("Variable collections", "Space", "Added")]);
    }

    #[test]
    fn given_a_dialog_with_nothing_to_publish_or_one_that_cannot_be_read_when_it_is_read_then_it_holds_no_change_or_says_what_is_wrong() {
        // Given the dialog of a library that is up to date
        let unchanged = outline(&["- button \"Unchanged (3)\" [focusable=true]", "- statictext \"Unchanged\"", "- statictext \"(3)\""]);
        // And one that counts two changes where one has a status this reader does not know
        let odd = outline(&["- button \"Changes (2 of 2)\" [focusable=true]", "- statictext \"Changes\"", "- statictext \"(2 of 2)\"", "- statictext \"Components\"", "- statictext \"Card\"", "- statictext \"Added\"", "- statictext \"Chip\"", "- statictext \"Transmogrified\""]);

        // When each is read, and a page with no dialog
        let (none, unread, absent) = (changes(&unchanged), changes(&odd), changes("- button \"Assets\""));

        // Then the first holds nothing, the second names the two counts and what it saw, the third says there is no dialog
        assert_eq!(none, Ok(Vec::new()));
        assert!(unread.as_ref().is_err_and(|e| e.contains("counts 2 changes and 1 could be read") && e.contains("Transmogrified")), "{unread:?}");
        assert_eq!(absent, Err("the page shows no publish dialog".to_string()));
    }
}
