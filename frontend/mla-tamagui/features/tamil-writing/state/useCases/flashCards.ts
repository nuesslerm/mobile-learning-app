import type { Handler, Message } from '@lib/use-case';

import type { CardReview, Direction, FlashCardProgressPort, ratings, Reviews } from '../../domain/lessons/flashCards';
import type { TamilAudioPort } from '../../domain/lessons/ports';

type Ports = { flashCards: FlashCardProgressPort; audio: TamilAudioPort };

/** The reviews of a deck in one direction, and when they were read. */
export type FlashSession = { direction: Direction; reviews: Reviews; at: number };

export type LoadFlashCards = Message<'LoadFlashCards', Promise<FlashSession>> & { cardIds: readonly string[] };
export const loadFlashCardsHandler: Handler<LoadFlashCards, Ports> = async ({ cardIds }, { flashCards }) => {
  const direction = await flashCards.readDirection();
  const reviews = await flashCards.read(cardIds, direction);
  return { direction, reviews, at: Date.now() };
};

/** Shows the deck from its other side from now on. */
export type TurnFlashCards = Message<'TurnFlashCards', Promise<FlashSession>> & { cardIds: readonly string[]; direction: Direction };
export const turnFlashCardsHandler: Handler<TurnFlashCards, Ports> = async ({ cardIds, direction }, { flashCards, audio }) => {
  const reviews = await flashCards.read(cardIds, direction);
  await flashCards.setDirection(direction);
  audio.stop();
  return { direction, reviews, at: Date.now() };
};

/** Records how well a card was known, which schedules it again. */
export type RateFlashCard = Message<'RateFlashCard', Promise<{ review: CardReview; at: number }>> & { cardId: string; direction: Direction; reps: number; grade: typeof ratings[number] };
export const rateFlashCardHandler: Handler<RateFlashCard, Ports> = async ({ cardId, direction, reps, grade }, { flashCards, audio }) => {
  const review = await flashCards.rate(cardId, direction, reps, grade, new Date());
  audio.stop();
  return { review, at: Date.now() };
};
