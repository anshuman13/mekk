import { z } from 'zod';
import { DESIGN_THEMES } from '../../../../shared/build/design.js';
import type { TaskLink } from '../types.js';
import { boardTool } from './data.js';
import { defineTool, type Tool } from './tool.js';

const NO_TASK = 'This chat does not work on a task of a build.';

export const taskDoneTool = defineTool({
  name: 'task_done',
  description:
    "Say that this build task, or the subtask you were given, is finished. Mekk then checks and commits it. Only this call finishes it: ending your turn doesn't.",
  schema: {
    summary: z
      .string()
      .min(1)
      .max(1000)
      .describe('What changed and what a later task needs to know, in 1 to 4 short sentences.'),
    works: z
      .string()
      .max(300)
      .optional()
      .describe(
        'What the user can do now that they could not before, in one plain sentence. Omit when they notice nothing.',
      ),
    no_commit: z.string().min(1).max(300).optional().describe('Only when nothing had to change: why not.'),
  },
  async handler({ summary, works, no_commit }, { host }) {
    return host.task ? host.task.done({ summary, works, noCommit: no_commit }) : NO_TASK;
  },
});

export const taskBlockedTool = defineTool({
  name: 'task_blocked',
  description:
    'Ask the user for a decision this build task cannot go on without. The task waits for the answer, which comes as a message in this session. End your turn after the call.',
  schema: {
    question: z.string().min(1).max(500).describe('The question, in words the user knows.'),
    example: z.string().max(500).optional().describe('One concrete example that shows what the question is about.'),
    answers: z
      .array(
        z.object({
          answer: z.string().min(1).max(200),
          result: z.string().min(1).max(300).describe('What the user gets with this answer.'),
        }),
      )
      .min(2)
      .max(5),
  },
  async handler({ question, example, answers }, { host }) {
    if (!host.task) return NO_TASK;
    return host.task.blocked({
      question,
      example,
      answers: answers.map((a) => ({ text: a.answer, result: a.result })),
    });
  },
});

const pictures = z
  .array(
    z.object({
      state: z.string().min(1).max(200).describe('The name of the state in the sketch.'),
      theme: z.enum(DESIGN_THEMES),
      file: z.string().describe('The path of the PNG.'),
    }),
  )
  .max(200)
  .optional()
  .describe('Only pictures that Compare did not save in the folder you were given.');

const said = (max: number) => z.string().min(1).max(max);

const planDoneTool = defineTool({
  name: 'plan_done',
  description: 'The feature file is ready. Mekk checks it and starts the build agent.',
  schema: {},
  async handler(_, { host }) {
    return host.task ? host.task.step({ kind: 'plan' }) : NO_TASK;
  },
});

const reviewDoneTool = defineTool({
  name: 'review_done',
  description: 'The review is finished. Mekk checks and commits what you fixed.',
  schema: {
    fixed: z.array(said(300)).describe('What you fixed yourself, each in words the user knows.'),
    bugs: z
      .array(
        z.object({
          text: said(1000).describe('What fails, when, and where in the code.'),
          group: said(200).optional().describe('The group of tasks it belongs to, when the feature has groups.'),
        }),
      )
      .describe('What goes back to the build agent.'),
    board: z
      .array(z.object({ title: said(100), text: said(1000) }))
      .describe('What goes on the Board, each as a task in words the user knows.'),
    undecided: z.array(said(500)).describe('What the user must decide, each as a question with your suggestion.'),
    screens: z
      .array(
        z.object({
          id: z.string(),
          pictures,
          problem: said(500).optional().describe('Which states have no picture, and why.'),
        }),
      )
      .describe('An entry for every screen you were given.'),
  },
  async handler(r, { host }) {
    return host.task ? host.task.step({ kind: 'review', ...r }) : NO_TASK;
  },
});

const recapDoneTool = defineTool({
  name: 'recap_done',
  description:
    'Hand in what the user has now. Only this call finishes the recap. Write for someone who knows the product and not the code: plain words, no file names, no task numbers.',
  schema: {
    parts: z
      .array(
        z.object({
          id: z.string(),
          now: z
            .string()
            .min(1)
            .max(200)
            .describe('What works now, or for a part that is not finished what is there and what is missing.'),
          try: z
            .string()
            .max(200)
            .optional()
            .describe('How to try it, such as "Open any paid order from the last 30 days". Omit when it cannot be.'),
        }),
      )
      .describe('One entry per part you were given.'),
    left: z
      .array(
        z.object({
          task: z.number().int().min(1).optional().describe('The number of the task that waits for it.'),
          title: z.string().min(1).max(100).describe('What the user has to do, such as "Add the mail password".'),
          detail: z.string().max(300).describe('What happens then.'),
        }),
      )
      .max(10)
      .describe('Only what needs the user. Each task that is not done has one.'),
    unchecked: z
      .array(said(300))
      .max(10)
      .describe('What nobody could check, each in a few words the user knows, such as "A refund to a real card".'),
  },
  async handler(r, { host }) {
    return host.task ? host.task.step({ kind: 'recap', ...r }) : NO_TASK;
  },
});

const lookDoneTool = defineTool({
  name: 'look_done',
  description: 'The idea is worked out and saved on the Board, or nothing was worth it.',
  schema: {
    idea: said(200).optional().describe('The title of the task you worked out. Omit when there is none.'),
    tried: said(300).optional().describe('Where you looked, in one sentence, so the next one looks elsewhere.'),
  },
  async handler(r, { host }) {
    return host.task ? host.task.step({ kind: 'look', ...r }) : NO_TASK;
  },
});

export const TASK_TOOLS = [taskDoneTool, taskBlockedTool] as Tool[];

// What the agent of a task, or of a step beside the tasks of a build, hands its work in with.
export const taskTools = (kind: TaskLink['kind']) =>
  ({
    task: TASK_TOOLS,
    plan: [planDoneTool, taskBlockedTool],
    review: [reviewDoneTool],
    recap: [recapDoneTool],
    look: [lookDoneTool, boardTool],
  })[kind] as Tool[];
