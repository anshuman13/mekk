// What GET /api/setup returns: the parts Mekk needs, with their state. Clients show only the rows that are not ok.

export type SetupState = 'ok' | 'missing' | 'expired' | 'failing';

// What the row's one button does; value depends on kind:
// signin: a login id for POST /api/signin, which answers with a SignIn.
// terminal: a command to run in a terminal on the server's Mac (a client without one shows or copies it).
// post: a path to POST without a body on this server, then read the setup again.
// connectors: the Claude account (main, alt, alt2) whose claude.ai connectors to open.
// page: a page of the client: 'macs', the Mac address in Settings, or 'models', the Claude accounts there.
// recheck: empty; read the setup again.
export type SetupAction = {
  label: string;
  kind: 'signin' | 'terminal' | 'post' | 'connectors' | 'page' | 'recheck';
  value: string;
};

// id: claude:<account>, same-account (two of them hold one account), codex, openrouter, folder, hub, phone or scan:<name>. text is one sentence. A row that is ok has no action.
export type SetupRow = { id: string; state: SetupState; text: string; action?: SetupAction };

// GET /api/setup/accounts: the Claude accounts of the server's Mac, each with the login id for POST /api/signin and who it
// is signed in as. slot is the account's name in Mekk, such as Work. same says which other slots hold this account.
// The emails are shown in the apps and never logged.
export type ClaudeAccount = {
  id: string;
  slot: string;
  state: 'in' | 'lost' | 'none';
  email?: string;
  org?: string;
  same?: string;
  // When a full account has room again.
  fullUntil?: number;
  // How much is left, in percent, of the next 5 hours and of the week.
  left?: { hours?: number; week?: number };
  // The open chats and due routines that go on by themselves once a signed out account is back.
  waiting?: { id: string; title: string; routine?: true }[];
};
// codex: the ChatGPT account. install: Codex is not on this Mac, so its sign-in installs it first.
export type ClaudeAccounts = {
  mac: string;
  accounts: ClaudeAccount[];
  codex?: ClaudeAccount & { install?: boolean };
};

// One sign-in the server runs through the provider's CLI. Open url in a browser. paste: the page then shows a code to send
// with POST /api/signin/code. Without paste, userCode is typed on the page and GET /api/signin tells when it is done.
// slot: the name of the Claude account it signs in. A missing one needs the CLI first: POST it again with install, and GET
// /api/signin tells when installing went over into waiting. expects: the address it is signed in with now.
// done: email is who is signed in, and warns says that this is another account than before or one Mekk already has.
// failed: error is a sentence, detail the CLI's own line, again the label of the button that starts over.
// POST /api/signout with an id signs that account out.
export type SignIn = {
  id: string;
  slot?: string;
  state: 'waiting' | 'missing' | 'installing' | 'done' | 'failed';
  paste: boolean;
  url?: string;
  userCode?: string;
  expects?: string;
  email?: string;
  warns?: string;
  error?: string;
  detail?: string;
  again?: string;
  // What helps when the page refuses, and the provider's own page about it.
  note?: string;
  docs?: string;
};
