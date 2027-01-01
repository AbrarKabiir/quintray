# 31. When a card comes back

FSRS answers one question: after how many days will somebody still know this card with a chance of 90%? Everything else is a decision of Quintray.

**Quintray uses FSRS-7 from the crate `fsrs`, with the numbers that come with it.** The older SM-2 method is simpler, but it multiplies a wait by a fixed factor and does not know how much was forgotten. FSRS-7 also takes the hours between two answers on the same day into account.

| Question | Decision | Why |
| --- | --- | --- |
| When does a day start? | At 4 in the morning, on the clock of the PC | A late evening still belongs to the day before |
| What does a card keep? | The day it comes back, not the minute | In the morning all cards of the day are there |
| A card that was wrong | Comes again after 10 minutes, or earlier when nothing else is left | Nobody waits in front of an empty page |
| The longest wait | One year | FSRS would go far beyond the end of a course |
| The shortest, if it was right | One day | Half a day makes no sense when days are counted |
| New cards | 20 a day, can be changed | Every new card comes back several times in the next weeks |
| The clock jumps back | Cards that were answered "in the future" count as due, and the page says that the clock is wrong. Looking changes nothing | A PC with an empty battery believes that it is 2020. Moving all the dates would destroy months of work |

- **No code asks Windows for the time in the middle of a calculation.** Every function takes `now`. So the tests can put a card on the night of 28 March 2027, which has 23 hours in Berlin.
- **FSRS does not learn from the answers yet.** For that it needs hundreds of them. They are all kept, so a later release can do it.
