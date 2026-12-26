import { expect, it } from 'bun:test';
import cases from '../fixtures/waiting-line.json';
import { waitingLine } from './waitingLine';

for (const c of cases) it(c.name, () => expect(waitingLine(c.titles, c.kept)).toBe(c.expected));
