# 4. Threads instead of async

Decided on 29 December 2026.

**Context.** The core starts engines, reads what they say and waits. At most 6 run at once.

**Decision.** One ordinary thread per running job, and two short ones that empty the engine's pipes. A cancel is a shared flag that is looked at every 50 ms.

**Alternatives.** Async with Tokio is made for thousands of waiting connections. Here it would add a runtime to the core and the command line, and split the code into functions that may block and functions that may not.

**Result.** The core needs no runtime, and every function can be read from top to bottom.

**Cost.** A waiting job wakes up 20 times a second. That does not show in the processor use.
