//! Each of the app's screens on the iPhone and in the browser put to three vision models of different subscriptions at once.
//! What they say is advice: it is recorded, and a pair is judged again only when a picture or what is asked has changed.
use super::pairs::{pairs, Pair};
use super::ports::{Judge, Judges, Question, Visits};
use super::{failed, Failure};
use crate::domain::app::pages::SCREEN;
use crate::domain::app::twins::nameable;
use crate::domain::app::verdicts::{counts, places, prompt, read, Named, Said, PICTURES};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::rc::Rc;
use std::sync::{mpsc, Mutex, PoisonError};
use use_case::blocking::{Handler, Message};

pub const SCHEMA: &str = "design-verdicts/1";
/// How many models look at a pair, and how many have to answer before what they say counts.
const SEATS: usize = 3;
const QUORUM: usize = 2;
/// A model that gives no answer this often in a row is not asked again.
const STRIKES: usize = 2;

const NO_PANEL: &str = "see which vision models answer: wf rca models --job judge:vision";

/// What judging works on: the captures, and the models that look at them.
pub struct Judging {
    pub visits: Rc<dyn Visits>,
    pub judges: Box<dyn Judges>,
}

pub struct JudgeApp<'a> {
    pub skins: &'a [&'a str],
    /// Only the screens whose name holds this.
    pub only: Option<&'a str>,
    /// How many pairs are looked at at once.
    pub jobs: usize,
    /// The record, read first and written after each pair.
    pub out: &'a Path,
}

impl Message for JudgeApp<'_> {
    type Output = Value;
    type Error = Failure;
}

/// The models there are, cheapest first, each with how often in a row it gave no answer.
struct Panel(Mutex<Vec<(Judge, usize)>>);

impl Panel {
    /// The first model this pair has not asked whose subscription none of the other seats use.
    fn next(&self, asked: &[Judge], in_use: &[String]) -> Option<Judge> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.iter().find(|(one, strikes)| *strikes < STRIKES && !asked.contains(one) && !in_use.contains(&one.subscription)).map(|(one, _)| one.clone())
    }

    fn told(&self, judge: &Judge, answered: bool) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, strikes)) = all.iter_mut().find(|(one, _)| one == judge) {
            *strikes = if answered { 0 } else { *strikes + 1 };
        }
    }

    fn silent(&self) -> Vec<String> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.iter().filter(|(_, strikes)| *strikes >= STRIKES).map(|(one, _)| one.model.clone()).collect()
    }
}

/// Who was asked about one pair, and the subscriptions its seats hold.
#[derive(Default)]
struct Asked {
    judges: Vec<Judge>,
    in_use: Vec<String>,
}

/// One seat: its model's answer, or the next model's that fits where that one gave none.
fn seat(judges: &dyn Judges, panel: &Panel, asked: &Mutex<Asked>, question: &Question, silent: &Mutex<Vec<String>>) -> Option<(String, Vec<Said>)> {
    loop {
        let judge = {
            let mut asked = asked.lock().unwrap_or_else(PoisonError::into_inner);
            let judge = panel.next(&asked.judges, &asked.in_use)?;
            asked.judges.push(judge.clone());
            asked.in_use.push(judge.subscription.clone());
            judge
        };
        let answer = judges.ask(&judge, question).and_then(|text| read(&text).ok_or_else(|| format!("no list of differences: {}", text.chars().take(120).collect::<String>())));
        panel.told(&judge, answer.is_ok());
        match answer {
            Ok(said) => return Some((judge.model, said)),
            Err(why) => {
                asked.lock().unwrap_or_else(PoisonError::into_inner).in_use.retain(|one| *one != judge.subscription);
                silent.lock().unwrap_or_else(PoisonError::into_inner).push(format!("{}: {why}", judge.model));
            }
        }
    }
}

struct Judged {
    pair: Value,
    answered: usize,
    silent: Vec<String>,
}

fn judged(judges: &dyn Judges, panel: &Panel, mut pair: Value, named: &[Named], question: &Question) -> Judged {
    let (asked, silent) = (Mutex::default(), Mutex::default());
    let mut heard: Vec<(String, Vec<Said>)> = std::thread::scope(|threads| {
        let seats: Vec<_> = (0..SEATS).map(|_| threads.spawn(|| seat(judges, panel, &asked, question, &silent))).collect();
        seats.into_iter().filter_map(|one| one.join().ok().flatten()).collect()
    });
    heard.sort_by(|(a, _), (b, _)| a.cmp(b));
    pair["models"] = heard.iter().map(|(model, _)| model.as_str()).collect();
    pair["places"] = Value::Array(places(&heard, named));
    Judged { pair, answered: heard.len(), silent: silent.into_inner().unwrap_or_else(PoisonError::into_inner) }
}

/// What the models looked at: a pair whose pictures and question are the same has the same verdict.
fn looked_at(question: &Question) -> String {
    let mut hash = Sha256::new();
    hash.update(&question.prompt);
    for (_, picture) in &question.pictures {
        hash.update(Sha256::digest(picture));
    }
    hash.finalize().iter().take(8).map(|byte| format!("{byte:02x}")).collect()
}

impl Judging {
    fn question(&self, pair: &Pair) -> Result<(Vec<Named>, Question), Failure> {
        let named = nameable(&self.visits.elements(&pair.web)?);
        let pictures = [(PICTURES[0], self.visits.shot(&pair.ios)?), (PICTURES[1], self.visits.shot(&pair.web)?)];
        let prompt = prompt(&named, SCREEN);
        Ok((named, Question { prompt, pictures }))
    }
}

fn is_of(row: &Value, pair: &Pair) -> bool {
    row["id"] == *pair.id && row["skin"] == *pair.skin
}

impl Handler<JudgeApp<'_>> for Judging {
    fn handle(&mut self, JudgeApp { skins, only, jobs, out }: JudgeApp<'_>) -> Result<Value, Failure> {
        let (pairs, unpaired) = pairs(&*self.visits, skins, only)?;
        let before = self.judges.recorded(out)?.unwrap_or_default();
        let mut record: Vec<Value> = before["pairs"].as_array().cloned().unwrap_or_default();
        let panel = Panel(Mutex::new(self.judges.offered()?.into_iter().map(|one| (one, 0)).collect()));
        let (mut kept, mut new, mut unjudged, mut silent) = (0, 0, Vec::new(), Vec::new());
        let judges = &*self.judges;
        std::thread::scope(|threads| -> Result<(), Failure> {
            let (done, results) = mpsc::channel::<Judged>();
            let (mut waiting, mut busy) = (pairs.iter(), 0);
            loop {
                while busy < jobs {
                    let Some(pair) = waiting.next() else { break };
                    let (named, question) = self.question(pair)?;
                    let of = looked_at(&question);
                    if record.iter().any(|row| is_of(row, pair) && row["of"] == of) {
                        kept += 1;
                        continue;
                    }
                    let (done, panel, row) = (done.clone(), &panel, json!({ "screen": pair.name, "id": pair.id, "skin": pair.skin, "of": of }));
                    // The receiver is gone only after a failure already ended the run.
                    threads.spawn(move || done.send(judged(judges, panel, row, &named, &question)).ok());
                    busy += 1;
                }
                if busy == 0 {
                    return Ok(());
                }
                let Ok(one) = results.recv() else { return Ok(()) };
                busy -= 1;
                silent.extend(one.silent);
                if one.answered < QUORUM {
                    unjudged.push(one.pair["screen"].clone());
                    continue;
                }
                new += 1;
                record.retain(|row| row["id"] != one.pair["id"] || row["skin"] != one.pair["skin"]);
                record.push(one.pair);
                judges.record(out, &json!({ "schema": SCHEMA, "pairs": record }))?;
            }
        })?;
        if new + kept == 0 && !pairs.is_empty() {
            return Err(failed(format!("no pair was answered by {QUORUM} models: {}", silent.first().map_or("no model is offered", String::as_str)), NO_PANEL));
        }
        let asked: Vec<&Value> = record.iter().filter(|row| pairs.iter().any(|pair| is_of(row, pair))).collect();
        let sum = asked.iter().map(|row| counts(&row["places"])).fold([0; 3], |sum, one| [0, 1, 2].map(|at| sum[at] + one[at]));
        Ok(json!({ "verdicts": out, "judged": new, "kept": kept, "unjudged": unjudged, "likelyDefects": sum[0], "platformStyle": sum[1], "byOneOnly": sum[2], "gaveUpOn": panel.silent(), "noAnswers": silent.len(), "unpaired": unpaired }))
    }
}

#[cfg(test)]
mod tests {
    use super::{Judge, JudgeApp, Judging};
    use crate::testing::ports::{GivenJudges, GivenVisits};
    use serde_json::{json, Value};
    use std::path::Path;
    use std::rc::Rc;
    use use_case::blocking::UseCase;

    const SAME: &str = r#"[{"element": "screen", "difference": "The bar is higher.", "kind": "likely defect"}]"#;

    fn offered(all: &[(&str, &str)]) -> Vec<Judge> {
        all.iter().map(|(model, subscription)| Judge { model: model.to_string(), subscription: subscription.to_string() }).collect()
    }

    fn judging(judges: &GivenJudges, shot: usize) -> UseCase<Judging> {
        let visits = GivenVisits { screens: vec![("a", "/settings", "base"), ("b", "/settings/about", "base"), ("c", "/tamil", "base")], skins: vec!["orca"], shot };
        UseCase::bind(Judging { visits: Rc::new(visits), judges: Box::new(judges.clone()) })
    }

    fn judge(judges: &GivenJudges, shot: usize) -> Result<Value, String> {
        judging(judges, shot).run(JudgeApp { skins: &["orca"], only: None, jobs: 1, out: Path::new("verdicts.json") }).map_err(|f| f.error)
    }

    #[test]
    fn given_a_model_that_never_answers_when_pairs_are_judged_then_the_next_of_another_subscription_sits_in_and_it_is_given_up_on() {
        // Given four subscriptions' models, where the cheapest gives no answer, and a second model of a subscription already seated
        let judges = GivenJudges::new(offered(&[("go/silent", "go"), ("mini/one", "mini"), ("mini/two", "mini"), ("kimi/one", "kimi"), ("codex/one", "codex")]), |model| (model != "go/silent").then(|| SAME.to_string()));
        // When three screens are judged one after the other
        let told = judge(&judges, 8).unwrap();
        // Then each was judged by three models of different subscriptions
        let record = judges.record.lock().unwrap().clone().unwrap();
        let models: Vec<&Value> = record["pairs"].as_array().unwrap().iter().map(|pair| &pair["models"]).collect();
        assert_eq!(models, [&json!(["codex/one", "kimi/one", "mini/one"]); 3]);
        assert_eq!((&told["judged"], &told["likelyDefects"], &told["gaveUpOn"]), (&json!(3), &json!(3), &json!(["go/silent"])));
        // And the silent one was not asked about the third
        assert_eq!(judges.asked.lock().unwrap().iter().filter(|model| *model == "go/silent").count(), 2);
    }

    #[test]
    fn given_judged_pairs_when_they_are_judged_again_then_only_one_whose_picture_changed_is_asked_about() {
        // Given three pairs judged before
        let judges = GivenJudges::new(offered(&[("a/one", "a"), ("b/one", "b"), ("c/one", "c")]), |_| Some(SAME.to_string()));
        judge(&judges, 8).unwrap();
        // When they are judged again with the same pictures, and then with others
        let again = judge(&judges, 8).unwrap();
        let changed = judge(&judges, 12).unwrap();
        // Then the first time nobody was asked, and the second time each pair's verdict was replaced
        assert_eq!((&again["judged"], &again["kept"], &changed["judged"]), (&json!(0), &json!(3), &json!(3)));
        assert_eq!(judges.record.lock().unwrap().as_ref().unwrap()["pairs"].as_array().map(Vec::len), Some(3));
    }

    #[test]
    fn given_one_model_that_answers_when_pairs_are_judged_then_nothing_is_recorded_and_it_fails() {
        // Given two subscriptions, of which one answers
        let judges = GivenJudges::new(offered(&[("a/one", "a"), ("b/one", "b")]), |model| (model == "a/one").then(|| "[]".to_string()));
        // When the pairs are judged
        let failure = judge(&judges, 8).unwrap_err();
        // Then one voice is no verdict
        assert!(failure.starts_with("no pair was answered by 2 models: b/one: "), "{failure}");
        assert_eq!(*judges.record.lock().unwrap(), None);
    }
}
