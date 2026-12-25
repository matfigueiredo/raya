# Mergulho

For a feature with several decisions, which may become more than one task.

## 1. Find out before asking

Size it up first. If the request is simple, with no decision only the person can make, do not interview: go straight to step 4 with a single task.

Read the code and the project's earlier decisions. **Facts are your job. Decisions belong to the person.** Never ask what you can find out.

## 2. Interview in rounds

Treat the plan as a tree: each decision opens others.

- In each round, ask every question that can be answered now without guessing another answer. One that depends on a question still open waits for the next round.
- Each question has a recommended answer, other options, and always room for the person to write their own.
- A written answer outweighs the options. If it changes other questions, redo the round.

What makes a question good:

- **It changes what will be built.** If both answers lead to the same code, do not ask.
- **It uses a concrete case.** "Ana applies a coupon at 11:58 pm and pays at 12:03 am. How much does she pay?" instead of "how should expiry work?".
- **It shows a contradiction.** If what the person said does not match the code, show both sides and ask which one holds.
- **It settles the words.** If a term has two meanings, propose one name and use only that.

Keep apart what you **already know**, what you **assumed** and what is **still to decide**. Nothing assumed in silence.

## 3. Keep what was decided

- Do not change any file during the interview. What was decided stays in the plan and reaches every agent.
- Once a term is clear, use only that one from then on and record it under "already know".
- Also record a decision that is hard to undo, or that will surprise whoever comes later, with its reason.

## 4. Split into tasks

The interview ends when no decision is open. Then split and show the tasks: that screen is where the person confirms the understanding.

- **use the fewest tasks that solve it; just one is a good answer.** Each task is one more agent reading the same code. Separate only what can run at the same time or is too big for one agent;
- consecutive steps on the same subject, tests and small touch-ups stay inside the task they belong to, never in a task of their own;
- each task delivers something you can see working, end to end;
- each task fits one agent and says which others it depends on;
- tasks that run at the same time do not touch the same files;
- each task carries the situations that prove it works.

Each agent follows **Rasante** from step 3, with the agreement already made.

## 5. Replan

If an agent finds something that changes the plan, it stops and says so. Show the finding, the question and which tasks change. The plan changes only after the person says yes. Keep the question that was missing for the project's next interviews.
