//! The same for a synchronous program: its handler may borrow its ports and change them, and its message may borrow what it asks about.
use super::{opened, told};

/// A request to one use case. Its type name is the use case's name in the trace.
pub trait Message {
    type Output;
    type Error;
}

/// The use case of one message. Only [`UseCase::run`] calls `handle`.
pub trait Handler<M: Message> {
    fn handle(&mut self, message: M) -> Result<M::Output, M::Error>;
}

/// A handler that can only be run in its span.
pub struct UseCase<H>(H);

impl<H> UseCase<H> {
    pub fn bind(handler: H) -> Self {
        Self(handler)
    }

    /// Runs the use case in its span. One that panics leaves the outcome at `cancelled`.
    pub fn run<M: Message>(&mut self, message: M) -> Result<M::Output, M::Error>
    where
        H: Handler<M>,
    {
        let span = opened::<M>();
        let answer = span.in_scope(|| self.0.handle(message));
        told(&span, answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Add<'a>(&'a str);

    impl Message for Add<'_> {
        type Output = usize;
        type Error = &'static str;
    }

    struct AddHandler<'a> {
        words: &'a mut Vec<String>,
    }

    impl Handler<Add<'_>> for AddHandler<'_> {
        fn handle(&mut self, Add(word): Add<'_>) -> Result<usize, &'static str> {
            if word.is_empty() {
                return Err("empty");
            }
            self.words.push(word.to_string());
            Ok(self.words.len())
        }
    }

    #[test]
    fn given_a_handler_with_a_borrowed_port_when_it_runs_then_the_port_changed_and_the_answers_are_its_own() {
        // Given a use case over a list someone else owns
        let mut words = Vec::new();
        let mut add = UseCase::bind(AddHandler { words: &mut words });

        // When it runs with a word and without one
        let answers = [add.run(Add("one")), add.run(Add(""))];

        // Then the answers are the handler's and the list has the word
        assert_eq!(answers, [Ok(1), Err("empty")]);
        assert_eq!(words, ["one"]);
    }
}
