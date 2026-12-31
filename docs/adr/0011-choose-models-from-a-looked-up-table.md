# Choose models from a looked-up table

One hand-written file named eight models, gave each a strength from 2 to 7 and a yes or no for images, and listed the order to try them in for every **job type**. It used three of the **subscriptions** we hold and was out of date whenever a provider added a cheaper model. The order is now worked out. We keep only the list of subscriptions by hand. Which models a subscription offers is asked from the subscription, what a model can take in and what it costs comes from a public catalogue, and a model is given a job type only after it passes that job type's **entry test**. Among the models that passed, the cheapest runs first: flat-rate subscriptions before pay-per-use ones, then by price. The result is the **model table**.

## Considered options

- The hand-written order with strength numbers, which we had and dropped. Nobody re-measured a strength after writing it, and a new model needed an edit before it could be used.
- The public catalogue alone. It lists what a provider sells, not what our plan includes: it named 56 models for one subscription that offers us 32, and a model our login refuses.
- Ordering by price alone. A catalogue marks a model as taking images when it can only read text out of them, so the cheapest entry may be unable to do the job.
- Working out the order for image judging only and keeping the rest by hand. The owner chose every job type, since the same staleness applies to all of them.
- A second or different catalogue. The one chosen uses the same model names as the runner, so no mapping is needed. It sits behind a port and can be replaced.

## Consequences

- A new model costs one run of each entry test before it does any work. The results are kept with the run statistics.
- Three short lists stay hand-written because nothing can derive them: the subscriptions, the models that run only when asked for by name, and the rule that one vendor's models run only through that vendor's own command line.
- A live run needs the catalogue once a day and uses its cached copy otherwise. Tests use a pinned copy, so they give the same answer every time.
- Several models can judge the same image at once. A finding that at least two of three report is marked as agreed.
