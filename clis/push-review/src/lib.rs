//! `wf ci review`: `plan` names the commits to review, `ask` has a model judge the code they added, `post` puts the findings on the open pull
//! request. The three are apart so that the model runs in a step that holds no credential.
pub mod domain;
pub mod infrastructure;

pub use infrastructure::verb::run;
