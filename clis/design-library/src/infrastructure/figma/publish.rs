//! Publishing through Figma's own editor, the only way there is: Figma has no call for it. The editor runs in a browser
//! inside a Linux container, windowed on a screen of the container's own (Figma refuses a headless browser), so no window
//! can reach the owner's screen. Its profile, signed in once, is a volume of the container runtime, outside the repository.
use super::film::Film;
use crate::application::{failed, Failure};
use crate::domain::library::publish::Change;
use harness_browser::browser::{CONTAINER_BROWSERS, CONTAINER_IMAGE};
use base64::Engine as _;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use wf_login::{Frame, Input, Screen};

const BROWSER: &str = include_str!("browser.mts");
pub(super) const PROFILE: &str = "figma-student";
/// The container's screen, wide enough for the editor's panels, or for a sign-in the narrowest a window can be.
const EDITOR: [&str; 2] = ["1600", "1200"];
const PHONE: [&str; 2] = ["500", "1000"];
const PUBLISH_FILE: &str = "Publish this file";
const DIALOG: &str = "dialog \"Publish library\"";
const DESCRIPTION: &str = "Description of changes (optional)";
const CALL: Duration = Duration::from_secs(120);
const STARTED: Duration = Duration::from_secs(300);
const LOADED: Duration = Duration::from_secs(90);
const SHOWN: Duration = Duration::from_secs(30);
/// A dialog opens on the list its editor had cached, and replaces it about a second later.
const SETTLED: Duration = Duration::from_secs(10);
const PUBLISHED: Duration = Duration::from_secs(180);
const QUIT: Duration = Duration::from_secs(60);
/// How long a node stays on the film: the canvas goes on drawing after the editor shows.
const ON_SCREEN: Duration = Duration::from_secs(6);

const INSTALL: &str = "wf design publish runs where a container runtime is (OrbStack or Docker on the Mac): start it; if the first start was too slow, pull the image once that wf design publish --help names";
const SIGN_IN: &str = "sign in once: wf design publish --sign-in prints a link that shows Figma's sign-in page on any device, a phone is enough, and waits for the sign-in; then run this again";
const FFMPEG: &str = "install ffmpeg or set FFMPEG_PATH, or leave --record out";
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

    /// Whether the list is the file's own: the cached one names nothing unchanged, or counts more changes than there are.
    fn settled(&self) -> bool {
        let counted = self.outline.split_once("button \"Changes (").and_then(|(_, rest)| rest.split_once(')')?.0.split_once(" of "));
        self.listed() && self.outline.contains("button \"Unchanged (") && counted.is_none_or(|(chosen, all)| chosen == all)
    }
}

/// The publish dialog's changes, gathered from its outlines: it holds the rows near the ones in sight, never all of a long list.
struct Listing {
    wanted: usize,
    found: Vec<Change>,
    group: String,
    unread: Vec<String>,
}

impl Listing {
    fn opened(outline: &str) -> Result<Listing, String> {
        let dialog = outline.split_once(DIALOG).map(|(_, rest)| rest).ok_or("the page shows no publish dialog")?;
        let wanted = match dialog.split_once("button \"Changes (") {
            Some((_, listed)) => listed.split_once(" of ").and_then(|(_, rest)| rest.split_once(')')).and_then(|(count, _)| count.parse().ok()).ok_or("the publish dialog does not count its changes")?,
            None if dialog.contains("button \"Unchanged (") => 0,
            None => return Err("the publish dialog lists neither changes nor unchanged assets".into()),
        };
        let mut listing = Listing { wanted, found: Vec::new(), group: String::new(), unread: Vec::new() };
        listing.add(outline);
        Ok(listing)
    }

    /// Takes in the rows `outline` shows, and says whether one was new. Rows above its first heading are of the group read last.
    fn add(&mut self, outline: &str) -> bool {
        let dialog = outline.split_once(DIALOG).map_or("", |(_, rest)| rest);
        let end = ["button \"Unchanged (", "button \"Hidden (", "button \"Cancel\""].iter().filter_map(|end| dialog.find(end)).min().unwrap_or(dialog.len());
        let skipped = regex::Regex::new(r"^\(\d+ of \d+\)$|^\d+ changed |^Changes *$|^Publish library$").expect("a fixed pattern");
        self.unread = texts(&dialog[..end]).into_iter().filter(|text| !skipped.is_match(text)).collect();
        let how = |text: &String| ["Added", "Modified", "Removed", "Changed", "Renamed", "Moved", "Deprecated"].contains(&text.as_str());
        let (before, mut heading) = (self.found.len(), None);
        for (at, text) in self.unread.iter().enumerate() {
            match self.unread.get(at + 1) {
                _ if how(text) => {}
                Some(next) if how(next) => {
                    let known = self.found.iter().find(|one| one.name == *text && heading.as_ref().is_none_or(|group| one.group == *group));
                    if let Some(known) = known {
                        self.group = known.group.clone();
                    } else {
                        self.group = heading.clone().unwrap_or_else(|| self.group.clone());
                        self.found.push(Change { group: self.group.clone(), name: text.clone(), change: next.clone() });
                    }
                }
                _ => heading = Some(text.clone()),
            }
        }
        self.found.len() > before
    }

    fn whole(self) -> Result<Vec<Change>, String> {
        if self.found.len() != self.wanted {
            return Err(format!("the publish dialog counts {} changes and {} could be read; it last showed: {}", self.wanted, self.found.len(), self.unread.join(" | ")));
        }
        Ok(self.found)
    }
}

/// The container runtime, and the profile the browser in it publishes from.
pub(super) struct Container {
    /// A program that stands in for the container (`WF_DESIGN_BROWSER`): it takes the address and the screen's size and
    /// speaks the browser's lines.
    stand_in: Option<PathBuf>,
    profile: String,
    /// The video a visit is recorded to.
    recording: Option<PathBuf>,
}

/// The browser of one visit: a line asked, a line answered.
struct Tab {
    child: Mutex<Child>,
    line: Mutex<Line>,
}

struct Line {
    asks: Option<ChildStdin>,
    answers: Receiver<String>,
}

fn held<T>(one: &Mutex<T>) -> MutexGuard<'_, T> {
    one.lock().unwrap_or_else(|e| e.into_inner())
}

impl Line {
    fn answer(&self, within: Duration) -> Result<Value, String> {
        let line = self.answers.recv_timeout(within).map_err(|_| format!("no answer within {} s.", within.as_secs()))?;
        serde_json::from_str(&line).map_err(|_| format!("it answered {line}"))
    }
}

impl Container {
    pub(super) fn found(profile: &str, recording: Option<PathBuf>) -> Container {
        Container { stand_in: std::env::var_os("WF_DESIGN_BROWSER").map(PathBuf::from), profile: profile.to_string(), recording }
    }

    fn name(&self) -> String {
        format!("wf-design-{}", self.profile)
    }

    /// The command that runs the browser on `url`, on a screen of that size.
    fn command(&self, url: &str, [width, height]: [&str; 2]) -> Command {
        let Some(stand_in) = &self.stand_in else {
            let mut docker = Command::new("docker");
            docker.args(["run", "--rm", "-i", "--ipc=host", "--name", &self.name(), "-v", &format!("{}:/profile", self.name()), "-e", "WF_BROWSER_JS", "-e", &format!("BROWSERS={CONTAINER_BROWSERS}")]).env("WF_BROWSER_JS", BROWSER);
            docker.args([CONTAINER_IMAGE, "sh", "-c", r#"printf %s "$WF_BROWSER_JS" > /browser.mts && exec node /browser.mts "$@""#, "sh", url, width, height]);
            return docker;
        };
        let mut program = Command::new(stand_in);
        program.args([url, width, height]).env("WF_DESIGN_PROFILE", &self.profile);
        program
    }

    fn open(&self, url: &str, screen: [&str; 2]) -> Result<Tab, Failure> {
        let mut child = waits::spawn(self.command(url, screen).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())).map_err(|e| failed(format!("cannot start the container's browser: {e}"), INSTALL))?;
        let (asks, said) = (child.stdin.take().expect("a piped stdin"), child.stdout.take().expect("a piped stdout"));
        let (tell, answers) = channel();
        std::thread::spawn(move || BufReader::new(said).lines().map_while(Result::ok).try_for_each(|line| tell.send(line)));
        let tab = Tab { child: Mutex::new(child), line: Mutex::new(Line { asks: Some(asks), answers }) };
        let started = held(&tab.line).answer(STARTED);
        match started {
            Ok(ready) if ready["ready"] == json!(true) => Ok(tab),
            Ok(refused) => Err(failed(format!("the container's browser did not start: {}", refused["error"].as_str().unwrap_or("it gave no reason")), INSTALL)),
            Err(why) => {
                let mut said = String::new();
                let _ = held(&tab.child).kill();
                if let Some(mut errors) = held(&tab.child).stderr.take() {
                    let _ = std::io::Read::read_to_string(&mut errors, &mut said);
                }
                let taken = said.contains("is already in use");
                Err(failed(format!("the container's browser did not start: {why} {}", said.trim()), if taken { HELD } else { INSTALL }))
            }
        }
    }

    /// `work` on the browser opened on `url`. Whatever comes of it, the browser is quit, which saves its sign-in.
    fn visit<T>(&self, url: &str, screen: [&str; 2], work: impl FnOnce(&Arc<Tab>) -> Result<T, Failure>) -> Result<T, Failure> {
        let tab = Arc::new(self.open(url, screen)?);
        let [width, height] = screen.map(|side| side.parse().unwrap_or_default());
        let film = self.recording.as_deref().map(|path| Film::of(tab.clone(), path, (width, height))).transpose();
        let done = film.map_err(|e| failed(e, FFMPEG)).and_then(|film| {
            let done = work(&tab);
            // What the visit did stands, whatever became of its video.
            if let Some(Err(e)) = film.map(Film::end) {
                eprintln!("wf design publish: the recording was not written: {e}");
            }
            done
        });
        let quit = tab.quit();
        done.and_then(|done| quit.map(|()| done))
    }
}

impl Tab {
    fn call(&self, tool: &str, args: Value) -> Result<Value, Failure> {
        let asked = json!({ "tool": tool, "args": args });
        let mut line = held(&self.line);
        let sent = line.asks.as_mut().map_or(Err("it was quit".to_string()), |asks| writeln!(asks, "{asked}").map_err(|e| e.to_string()));
        let answer = sent.and_then(|()| line.answer(CALL)).map_err(|why| failed(format!("the container's browser did not answer {tool}: {why}"), HELD))?;
        if answer["ok"] != json!(true) {
            return Err(failed(format!("the container's browser refused {tool}: {}", answer["error"].as_str().unwrap_or_default()), LOOK));
        }
        Ok(answer["result"].clone())
    }

    fn ended(&self) -> bool {
        held(&self.child).try_wait().is_ok_and(|status| status.is_some())
    }

    fn page(&self) -> Result<Page, Failure> {
        Ok(Page::read(&self.call("state", json!({}))?))
    }

    /// What `attempt` finds, tried until it finds something; a failure ends it.
    fn tried<T>(&self, what: &str, within: Duration, mut attempt: impl FnMut() -> Result<Option<T>, Failure>) -> Result<T, Failure> {
        waits::wait_until(what, within, || attempt().transpose()).map_err(|missed| failed(missed.to_string(), LOOK))?
    }

    fn until(&self, what: &str, within: Duration, met: impl Fn(&Page) -> bool) -> Result<Page, Failure> {
        self.tried(what, within, || Ok(Some(self.page()?).filter(&met)))
    }

    /// Whether the control was pressed: one the editor has redrawn since it was read is not.
    fn click(&self, at: &str) -> Result<bool, Failure> {
        Ok(!self.call("click", json!({ "ref": at }))?["clicked"].is_null())
    }

    fn press(&self, role: &str, name: &str) -> Result<(), Failure> {
        self.tried(&format!("the {role} {name} to be pressed"), SHOWN, || match self.page()?.control(role, name) {
            Some(at) => Ok(self.click(at)?.then_some(())),
            None => Ok(None),
        })
    }

    /// Quits the browser through itself, so it saves its cookies, and waits until the container is gone.
    fn quit(&self) -> Result<(), Failure> {
        let asked = self.call("quit", json!({}));
        drop(held(&self.line).asks.take());
        let gone = waits::wait_until("the container's browser to quit", QUIT, || held(&self.child).try_wait().ok().flatten().map(|_| ()));
        if gone.is_err() {
            let _ = held(&self.child).kill();
        }
        asked.map(|_| ())
    }

    /// The publish dialog with its changes listed, reached from the editor through Assets and the libraries.
    fn dialog(&self) -> Result<Page, Failure> {
        let page = self.until("the Figma editor to load", LOADED, |page| page.control("button", "Assets").is_some() || page.signed_out())?;
        if page.signed_out() {
            return Err(failed("Figma is signed out in the container's browser", SIGN_IN));
        }
        // A loading editor shows the way to unpublished changes it no longer has, so the way is looked for on every read.
        let mut ways = vec!["Libraries", "Review unpublished changes", "Assets"];
        self.tried("the Publish this file button to show", SHOWN, || {
            let page = self.page()?;
            if page.control("button", PUBLISH_FILE).is_some() {
                return Ok(Some(()));
            }
            let way = ways.iter().find_map(|way| Some((*way, page.control("button", way)?)));
            if let Some((way, at)) = way {
                if self.click(at)? {
                    // Assets leads to the libraries; either of the others is the last press.
                    ways.retain(|other| way == "Assets" && *other != way);
                }
            }
            Ok(None)
        })?;
        self.press("button", PUBLISH_FILE)?;
        self.until("the publish dialog to list its changes", SHOWN, Page::listed)?;
        // A list too long to show its unchanged end, or a file with nothing unchanged, never says that it settled.
        self.until("the publish dialog to settle", SETTLED, Page::settled).or_else(|_| self.page())
    }

    /// Every change `dialog` lists. A long list is read to its end by bringing the last row read into sight.
    fn changes(&self, dialog: &Page) -> Result<Vec<Change>, Failure> {
        let mut listing = Listing::opened(&dialog.outline).map_err(|e| failed(e, LOOK))?;
        let last_read = |page: &Page, listing: &Listing| {
            let opens = format!("Include {} in publish", listing.found.last()?.name);
            page.controls.iter().find(|(role, name, _)| role == "checkbox" && name.starts_with(&opens)).map(|(_, _, at)| at.clone())
        };
        let mut last = last_read(dialog, &listing);
        while let Some(at) = last.filter(|_| listing.found.len() < listing.wanted) {
            self.call("reveal", json!({ "ref": at }))?;
            let more = waits::wait_until("the publish dialog to list more", SHOWN, || match self.page() {
                Ok(page) => listing.add(&page.outline).then_some(Ok(page)),
                Err(failure) => Some(Err(failure)),
            });
            let Ok(page) = more else { break };
            last = last_read(&page?, &listing);
        }
        listing.whole().map_err(|e| failed(e, LOOK))
    }

    /// The entry the version history holds that opens as `said` does.
    fn entry(&self, said: &str) -> Result<String, Failure> {
        let head: String = said.chars().take(40).collect();
        self.press("button", "Edit file menu")?;
        self.press("menuitem", "Show version history")?;
        let listed = self.until("the version history to list the publish", PUBLISHED, |page| page.texts.iter().any(|text| text.starts_with(&head)));
        let listed = listed.map_err(|failure| failed(format!("Publish was pressed, but the history shows no entry that opens with {head}: {}", failure.error), LOOK))?;
        Ok(listed.texts.into_iter().find(|text| text.starts_with(&head)).unwrap_or_default())
    }
}

/// The browser as the login viewer shows it: whichever window is in front, since a sign-in may open one of its own.
impl Screen for Tab {
    fn frame(&self) -> Result<Frame, String> {
        let shot = self.call("frame", json!({})).map_err(|failure| failure.error)?;
        let jpeg = base64::engine::general_purpose::STANDARD.decode(shot["jpeg"].as_str().unwrap_or_default()).map_err(|e| e.to_string())?;
        Ok(Frame { jpeg, editable: shot["editable"] == json!(true) })
    }

    fn input(&self, input: &Input) -> Result<(), String> {
        let (tool, args) = match input {
            Input::Tap { x, y } => ("tap", json!({ "x": x, "y": y })),
            Input::Scroll { x, y, dy } => ("scroll", json!({ "x": x, "y": y, "dy": dy })),
            Input::Text(text) => ("write", json!({ "text": text })),
            Input::Key(key) => ("key", json!({ "key": key })),
        };
        self.call(tool, args).map(|_| ()).map_err(|failure| failure.error)
    }
}

fn address(file: &str) -> String {
    format!("https://www.figma.com/design/{file}")
}

pub(super) fn unpublished(container: &Container, file: &str) -> Result<Vec<Change>, Failure> {
    container.visit(&address(file), EDITOR, |tab| {
        let dialog = tab.dialog()?;
        let found = tab.changes(&dialog)?;
        tab.press("button", "Cancel")?;
        Ok(found)
    })
}

pub(super) fn publish(container: &Container, file: &str, describe: &dyn Fn(&[Change]) -> String) -> Result<(Vec<Change>, Option<String>), Failure> {
    container.visit(&address(file), EDITOR, |tab| {
        let dialog = tab.dialog()?;
        let found = tab.changes(&dialog)?;
        if found.is_empty() {
            tab.press("button", "Cancel")?;
            return Ok((found, None));
        }
        let said = describe(&found);
        let field = dialog.control("textbox", DESCRIPTION).ok_or_else(|| failed("the publish dialog has no description field", LOOK))?;
        tab.call("type", json!({ "ref": field, "text": said }))?;
        tab.press("button", "Publish")?;
        tab.until("the publish to finish", PUBLISHED, |page| !page.outline.contains(DIALOG) && !page.texts.iter().any(|text| text.starts_with("Publishing library")))?;
        let entry = tab.entry(&said)?;
        Ok((found, Some(entry)))
    })
}

pub(super) fn film(container: &Container, file: &str, nodes: &[String]) -> Result<(), Failure> {
    let at = |node: &str| format!("{}?node-id={}", address(file), node.replace(':', "-"));
    let first = nodes.first().ok_or_else(|| failed("no node to film", "name one: --nodes <id>,<id>"))?;
    container.visit(&at(first), EDITOR, |tab| {
        for (index, node) in nodes.iter().enumerate() {
            if index > 0 {
                tab.call("goto", json!({ "url": at(node) }))?;
            }
            let shown = format!("node-id={}", node.replace(':', "-"));
            let page = tab.until("the Figma editor to load", LOADED, |page| page.signed_out() || (page.url.contains(&shown) && page.control("button", "Assets").is_some()))?;
            if page.signed_out() {
                return Err(failed("Figma is signed out in the container's browser", SIGN_IN));
            }
            waits::pace("a node held on the film", ON_SCREEN);
        }
        Ok(())
    })
}

/// Shows Figma's sign-in page, in the container's browser, through the login viewer of `wf secret login show`, says where,
/// and waits until Figma is signed in there; answers the profile that now holds the sign-in.
pub(super) fn sign_in(container: &Container) -> Result<String, Failure> {
    let at_home = |at: &Value| at["urls"].as_array().is_some_and(|urls| urls.iter().filter_map(Value::as_str).any(|url| url.starts_with("https://www.figma.com/files")));
    // Claimed first, so a stopped run closes the link and quits the browser.
    wf_kit::stop::claim();
    container.visit("https://www.figma.com/login", PHONE, |tab| {
        let shown = wf_login::show(tab.clone(), wf_login::LINK_LIFE).map_err(|e| failed(e, "tailscale status says whether this machine is on the tailnet"))?;
        eprintln!("wf design publish: sign in to Figma at {}", shown.link);
        let signed_in = waits::wait_until("Figma to be signed in, in the container's browser", wf_login::LINK_LIFE, || {
            if wf_kit::stop::requested() {
                return Some(Err(failed("the sign-in was stopped", SIGN_IN)));
            }
            match tab.call("where", json!({})) {
                Ok(at) => at_home(&at).then_some(Ok(())),
                Err(gone) if tab.ended() => Some(Err(gone)),
                Err(_) => None,
            }
        });
        signed_in.map_err(|missed| failed(missed.to_string(), SIGN_IN))??;
        shown.signed_in();
        Ok(container.profile.clone())
    })
}

#[cfg(test)]
mod tests {
    use super::Listing;
    use crate::domain::library::publish::Change;

    fn outline(lines: &[&str]) -> String {
        let head = ["- generic", "    - dialog \"Publish library\" [focusable=true,focused=true]", "- heading \"Publish library\"", "- statictext \"Publish library\"", "- textbox \"Description of changes (optional)\" [editable=\"plaintext\",focusable=true,required=false]"];
        let tail = ["- button \"Cancel\" [focusable=true]", "- statictext \"Cancel\"", "- button \"Publish\" [focusable=true]", "- statictext \"Publish\""];
        [&head[..], lines, &tail[..]].concat().join("\n")
    }

    fn changes(outline: &str) -> Result<Vec<Change>, String> {
        Listing::opened(outline)?.whole()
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
