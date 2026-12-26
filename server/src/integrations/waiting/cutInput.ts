// Long input of a request is cut in the live list, which goes to every client on each change.
const CUT = 4000;
const END = '\n…';

export const cut = (v: unknown): unknown =>
  typeof v === 'string' && v.length > CUT
    ? `${v.slice(0, CUT)}${END}`
    : Array.isArray(v)
      ? v.map(cut)
      : v && typeof v === 'object'
        ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, cut(x)]))
        : v;

export const wasCut = (v: unknown): boolean =>
  typeof v === 'string'
    ? v.length === CUT + END.length && v.endsWith(END)
    : Boolean(v) && typeof v === 'object' && Object.values(v as object).some(wasCut);
