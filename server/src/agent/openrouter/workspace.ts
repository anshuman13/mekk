import { execFile } from 'node:child_process';
import { realpathSync, statSync } from 'node:fs';
import { homedir } from 'node:os';
import { basename } from 'node:path';
import { STATE_DIR } from '../../config.js';

// Use directory descriptors throughout. Node's path-based rename cannot pin the approved parent.
const MOST_OUTPUT = 32000;
const helper = String.raw`
import json, os, stat, sys, secrets, hashlib
req=json.load(sys.stdin)
root=req['root']
directory=os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW
parent=os.open('/',directory)
for part in root.strip('/').split('/'):
    parent=os.open(part,directory,dir_fd=parent)
def identity(fd):
    s=os.fstat(fd)
    return [str(s.st_dev),str(s.st_ino)]
if identity(parent)!=req['identity']:
    sys.exit('The chat folder was replaced')
op=req['op']
if op=='pwd':
    os.fchdir(parent)
    os.execve('/bin/sh',['sh','-c','pwd'],{})
parts=req['path'].split('/')
for part in parts[:-1]:
    parent=os.open(part,directory,dir_fd=parent)
name=parts[-1]
fd=os.open(name,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK,dir_fd=parent)
s=os.fstat(fd)
if not stat.S_ISREG(s.st_mode):
    sys.exit('This is not a file')
if s.st_nlink!=1:
    sys.exit('This file is a link, which the tools do not follow')
if s.st_size>262144:
    sys.exit('The file is larger than 256 KB')
data=os.read(fd,262145)
if len(data)!=s.st_size:
    sys.exit('The file changed while it was read')
if b'\0' in data:
    sys.exit('The file is not text')
text=data.decode()
stamp=identity(parent)+identity(fd)+[hashlib.sha256(data).hexdigest()]
if op=='snapshot':
    print(json.dumps(stamp))
elif op=='edit':
    if stamp!=req['stamp']:
        sys.exit('The file changed while the user was asked. Read it again')
    found=text.count(req['old_string'])
    if found!=1:
        sys.exit('old_string is in the file '+str(found)+' times, and must be there once')
    out=text.replace(req['old_string'],req['new_string'],1).encode()
    if len(out)>262144:
        sys.exit('The file would be larger than 256 KB')
    tmp='.edit-'+secrets.token_hex(16)
    dest=os.open(tmp,os.O_CREAT|os.O_EXCL|os.O_WRONLY,0o600,dir_fd=parent)
    try:
        with os.fdopen(dest,'wb') as f:
            f.write(out)
            os.fchmod(f.fileno(),s.st_mode & 0o777)
        if os.stat(name,dir_fd=parent,follow_symlinks=False)!=s:
            sys.exit('The file changed during the edit. Read it again')
        os.replace(tmp,name,src_dir_fd=parent,dst_dir_fd=parent)
    finally:
        try: os.unlink(tmp,dir_fd=parent)
        except FileNotFoundError: pass
    print('Edited')
elif op=='lines':
    os.lseek(fd,0,0)
    os.dup2(fd,0)
    os.execve('/bin/sh',['sh','-c','exec /usr/bin/wc -l'],{})
elif op=='search':
    print('\n'.join(str(i)+': '+line for i,line in enumerate(text.splitlines(),1) if req['pattern'] in line))
else:
    sys.stdout.write(text)
`;

const lastLine = (text: string) => text.trim().split('\n').at(-1)?.trim();

// Why the helper stopped: its own words, or the last line of its error.
function failureOf(error: { code?: unknown; killed?: boolean }, said: string) {
  if (error.code === 'ERR_CHILD_PROCESS_STDIO_MAXBUFFER') return `The output is longer than ${MOST_OUTPUT} characters`;
  return lastLine(said) || (error.killed ? 'It took too long' : 'Workspace operation failed');
}

export function workspace(cwd: string) {
  const root = realpathSync(cwd);
  const { dev, ino } = statSync(root, { bigint: true });
  const identity = [String(dev), String(ino)];
  return (op: string, path: string, signal: AbortSignal, options: Record<string, unknown> = {}) =>
    new Promise<string>((resolve, reject) => {
      signal.throwIfAborted();
      const state = realpathSync(STATE_DIR);
      const target = `${root}/${path}`;
      const checked = /^\.(?:mekk|agentview)\/specs\/[^/]+\.md$/.test(path) ? `${root}/${basename(path)}` : target;
      if (
        root === '/' ||
        target.startsWith(`${state}/`) ||
        /\/(?:\.mekk|\.agentview|openrouter-private|\.ssh|\.aws|\.claude|\.codex)(?:\/|$)/i.test(checked)
      )
        throw new Error('Protected workspace');
      const child = execFile(
        '/usr/bin/python3',
        ['-I', '-S', '-c', helper],
        { cwd: '/', env: {}, encoding: 'utf8', maxBuffer: MOST_OUTPUT, timeout: 5000, killSignal: 'SIGKILL' },
        (error, out, said) => {
          signal.removeEventListener('abort', stop);
          if (error) reject(new Error(failureOf(error, said)));
          else resolve(out);
        },
      );
      function stop() {
        child.kill('SIGKILL');
      }
      signal.addEventListener('abort', stop, { once: true });
      child.stdin?.on('error', () => stop()).end(JSON.stringify({ root, identity, op, path, ...options }));
    });
}

export function gitCommit(cwd: string, message: string, signal: AbortSignal) {
  const root = realpathSync(cwd);
  const git = (args: string[]) =>
    new Promise<string>((resolve, reject) =>
      execFile(
        '/usr/bin/git',
        ['-c', 'core.hooksPath=/dev/null', '-c', 'core.fsmonitor=false', '-c', 'commit.gpgSign=false', ...args],
        {
          cwd: root,
          env: { HOME: homedir(), PATH: '/usr/bin:/bin', GIT_TERMINAL_PROMPT: '0', GIT_CONFIG_NOSYSTEM: '1' },
          encoding: 'utf8',
          maxBuffer: 32000,
          timeout: 20000,
          killSignal: 'SIGKILL',
          signal,
        },
        (error, out, said) =>
          error
            ? reject(new Error(`Commit failed: ${lastLine(said || out) || 'no reason given'}`))
            : resolve(out.trim()),
      ),
    );
  return git(['commit', '-a', '-q', '--no-verify', '-m', message]).then(() => git(['rev-parse', '--short', 'HEAD']));
}
