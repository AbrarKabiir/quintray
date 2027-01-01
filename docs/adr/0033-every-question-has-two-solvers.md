# 33. Every question has two solvers

Quintray makes up questions and says whether an answer is right. If it is wrong only once, a student learns something wrong and trusts it.

**One solver writes the steps of a person and is part of Quintray. The second one gets the answer in another way and lives only in the tests.** It reads the question as a text, so it also notices when the question does not say what was meant.

| Topic | Quintray | The test |
| --- | --- | --- |
| Number bases, two's complement | Dividing, adding places, flip and add 1 | The standard library, `i8` |
| IEEE 754 | Doubling the part behind the point, rounding by hand | The processor's own `f32` |
| Subnets | Blocks and powers of two | Counting every address of the network |
| Truth tables | One column after the other | Reads the formula again with a parser of its own |

- **The numbers in the steps are checked too.** Every "a = b" in them is worked out again.
- **How an answer is written does not matter:** spaces, capital letters, `0x`, a comma for the point, Bangla digits. What it says does: "8 digits" means 8 digits.
- **A question comes from a number.** The same number gives the same question on every PC, so a mistake that somebody reports can be made again.
- **A wrong answer becomes a card with its steps.** The question itself is the key, so the same mistake makes one card, and it comes back today.
