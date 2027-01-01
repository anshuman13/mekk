import type { Limits } from './limits.js';
import type { Usage } from './types.js';

// What a turn has used so far.
export class Spent {
  input = 0;
  output = 0;
  cost: number | null = null;
  // The tokens of the replies whose cost is not told.
  private uncounted = 0;

  constructor(private limits: Limits) {}

  add({ input, output, cost }: Usage) {
    this.input += input;
    this.output += output;
    if (cost === null) this.uncounted += input + output;
    else this.cost = (this.cost ?? 0) + cost;
  }

  over(): 'cost' | 'tokens' | null {
    if ((this.cost ?? 0) >= this.limits.cost) return 'cost';
    return this.uncounted >= this.limits.tokens ? 'tokens' : null;
  }
}
