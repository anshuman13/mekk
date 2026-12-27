import type { AgentSession } from '../session.js';

// What stopped the running turn: a usage limit until `reset`, or an account that is signed out.
export class UsageLimit {
  reset: number | null = null;
  signedOut = false;

  constructor(private s: AgentSession) {}

  get hit() {
    return this.reset !== null || this.signedOut;
  }

  // Whether the chat waits for its account once this turn has ended. A build waits by itself, and says so.
  get waits() {
    return this.hit && !this.s.task && !this.s.runs.buildFor(this.s.id);
  }

  clear() {
    this.reset = null;
    this.signedOut = false;
  }

  note(until: number) {
    const { driver, state, wait } = this.s;
    if (this.reset) return;
    driver.limitHit(until);
    if (state.session.running) this.reset = until;
    // A report while idle comes from a background agent, and cut no turn.
    else wait.start({ why: 'full', until, cut: false });
  }

  out(text: string) {
    // A build shows why it stopped, and does not go on after a sign-in by itself.
    if (this.s.task || this.s.runs.buildFor(this.s.id)) return this.s.system(text, true);
    this.signedOut = true;
  }
}
