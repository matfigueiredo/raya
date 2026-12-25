# Rasante

For a change that fits one task and one agent. No long interview and no document.

## 1. Understand it in the code

Before writing anything, find:

- where today's behaviour happens;
- the pattern the project already uses for something similar;
- how the project tests this part, and which command runs the tests.

What the code can tell you, find out. Do not ask.

## 2. Agree

Show in a few lines:

- **What I will change**, from the point of view of whoever uses it.
- **How I will prove it**: one to four concrete situations, as "I do this, that happens". Include at least one where something goes wrong, if there is one.
- **What is left out**, if it could cause confusion.

Ask only if there is a decision that changes what will be done and that the code does not answer. At most two questions, each with a recommended answer and room for the person to write their own. Wait for the go-ahead.

## 3. Do it

Make the smallest change that meets the agreement. Follow the existing pattern. Do not tidy what was not asked for: write it down and mention it at the end.

## 4. Test behaviour

Each test proves one of the agreed situations. For each one:

1. Write the test and see it fail before the change, for the right reason. An import error or a typo does not count.
   If it already passes, it protects something that works today: break the code on purpose, see it fail, and undo that.
2. Make the change and see it pass.
3. Ask: if someone breaks this behaviour tomorrow, does this test fail? If not, it proves nothing. Redo it or delete it.

Rules:

- Test from the outside, the way a caller would. Rewriting the inside without changing behaviour must not break the test.
- Do not mock the very code under test. Mock only what is outside the project, such as the network, the clock and payments.
- The expected result comes from the agreement, never copied from the program's output.
- Do not write tests to raise a number. If the change has no behaviour to test, such as a text or a colour, show the screen or the output instead.
- Never delete, skip or loosen an existing test to get a green result.

## 5. Check your own work

Before saying you are done:

- reread the original request and compare it with the change, line by line;
- take out of the code anything the request does not need;
- run the tests of the part you changed and the project's checker;
- use the change for real, when it can be opened or run.

## 6. Hand over

Say what changed and, for each agreed situation, the proof: the test or what you saw. Say also what you could not check. Without proof, do not say it is ready.

## When to stop and suggest Mergulho

Stop and say so if one of these shows up:

- more than two decisions only the person can make;
- a change to data already saved, or to something other systems use;
- work that needs more than one agent.

Say what you found and take it all to the interview. The person does not repeat anything.
