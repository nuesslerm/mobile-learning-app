use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use tracing::{field, Instrument, Span};

pub mod blocking;

/// A request to one use case. Its type name is the use case's name in the trace.
pub trait Message: Send + 'static {
    type Output: Send;
    type Error: Send;
}

/// The use case of one message. Only [`UseCase::run`] calls `handle`.
pub trait Handler<M: Message>: Send + Sync + 'static {
    fn handle(&self, message: M) -> impl Future<Output = Result<M::Output, M::Error>> + Send;
}

type Answer<'a, M> = Pin<Box<dyn Future<Output = Result<<M as Message>::Output, <M as Message>::Error>> + Send + 'a>>;

/// [`Handler`] with its future boxed, so a caller names the message and not the handler.
trait Bound<M: Message>: Send + Sync {
    fn answer(&self, message: M) -> Answer<'_, M>;
}

impl<M: Message, H: Handler<M>> Bound<M> for H {
    fn answer(&self, message: M) -> Answer<'_, M> {
        Box::pin(self.handle(message))
    }
}

pub struct UseCase<M: Message>(Arc<dyn Bound<M>>);

impl<M: Message> Clone for UseCase<M> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<M: Message> UseCase<M> {
    pub fn bind(handler: impl Handler<M>) -> Self {
        Self(Arc::new(handler))
    }

    /// Runs the use case in its span. A caller that goes away before the answer leaves the outcome at `cancelled`.
    pub async fn run(&self, message: M) -> Result<M::Output, M::Error> {
        let span = opened::<M>();
        let answer = self.0.answer(message).instrument(span.clone()).await;
        told(&span, answer)
    }
}

fn opened<M>() -> Span {
    let name = name::<M>();
    tracing::info_span!("app", otel.name = %format_args!("app.{name}"), app.use_case = name, app.outcome = "cancelled", otel.status_code = field::Empty)
}

fn told<T, E>(span: &Span, answer: Result<T, E>) -> Result<T, E> {
    if answer.is_ok() {
        span.record("app.outcome", "ok");
    } else {
        span.record("app.outcome", "error");
        span.record("otel.status_code", "ERROR");
    }
    answer
}

/// The type without its module and without its lifetimes or type arguments.
fn name<M: ?Sized>() -> &'static str {
    let path = std::any::type_name::<M>();
    let path = path.split('<').next().unwrap_or(path);
    path.rsplit("::").next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Echo(&'static str);

    impl Message for Echo {
        type Output = &'static str;
        type Error = ();
    }

    struct EchoHandler;

    impl Handler<Echo> for EchoHandler {
        async fn handle(&self, message: Echo) -> Result<&'static str, ()> {
            Ok(message.0)
        }
    }

    #[test]
    fn given_a_message_when_its_use_case_is_named_then_the_name_is_the_type_without_its_module() {
        assert_eq!(name::<Echo>(), "Echo");
    }

    #[test]
    fn given_a_message_that_borrows_or_is_generic_when_its_use_case_is_named_then_the_name_has_no_arguments() {
        struct Ask<'a, T>(#[allow(dead_code)] &'a T);
        assert_eq!(name::<Ask<'_, std::path::PathBuf>>(), "Ask");
    }

    #[tokio::test]
    async fn given_a_bound_handler_when_a_copy_of_the_use_case_runs_then_the_handler_answers() {
        // Given a use case and a copy of it
        let echo = UseCase::bind(EchoHandler);
        // When the copy runs
        let answer = echo.clone().run(Echo("hello")).await;
        // Then it is the handler's answer
        assert_eq!(answer, Ok("hello"));
    }
}
