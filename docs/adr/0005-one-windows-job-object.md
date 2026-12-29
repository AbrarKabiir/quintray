# 5. One Windows job object ends the engines with Quintray

Decided on 29 December 2026.

**Context.** When Quintray is killed in Task Manager, no engine may go on working.

**Decision.** At start, Quintray puts itself into a job object with "end everything when the last handle closes". Windows adds every child to the same job. Quintray holds the only handle and never closes it, so Windows does that when the process ends, for any reason.

**Alternatives.** A job per engine leaves a short gap between the start of the engine and its entry into the job. A program that watches Quintray could be killed as well.

**Result.** A test kills the program and checks that the engine is gone.

**Cost.** Any program that Quintray starts dies with it. So Quintray never opens a person's file in another program. It only asks the running Explorer to show the folder.
