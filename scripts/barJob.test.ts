import { afterAll, expect, test } from 'bun:test';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

// A fake launchctl on PATH: `print` answers like launchd for a job loaded from $FAKE_PROGRAM, or fails when it is empty.
const dir = mkdtempSync(join(tmpdir(), 'barjob-'));
writeFileSync(
  join(dir, 'launchctl'),
  `#!/bin/sh
[ "$1" = print ] || exit 64
[ -n "$FAKE_PROGRAM" ] || { echo "Could not find service" >&2; exit 113; }
printf '%s = {\\n\\tactive count = 1\\n\\tpath = /x/no.pradhan.agentview.bar.plist\\n\\tprogram = %s\\n\\tpid = 42\\n}\\n' "$2" "$FAKE_PROGRAM"
`,
);
chmodSync(join(dir, 'launchctl'), 0o755);
afterAll(() => rmSync(dir, { recursive: true, force: true }));

const script = join(import.meta.dir, 'barJob.sh');
const plist = (name: string, keepAlive: string, repo = '/repo') => {
  const file = join(dir, name);
  writeFileSync(file, `<key>KeepAlive</key>${keepAlive}\n<key>WorkingDirectory</key><string>${repo}</string>\n`);
  return file;
};
const once = '<dict><key>SuccessfulExit</key><false/></dict>';
const now = plist('now.plist', once);
const state = (loaded: string, wanted: string, file = now) => {
  const run = Bun.spawnSync(
    ['sh', '-c', `. "${script}"; bar_job_state gui/501/job "$1" "$2" /repo`, 'sh', wanted, file],
    {
      env: { ...process.env, PATH: `${dir}:${process.env.PATH}`, FAKE_PROGRAM: loaded },
    },
  );
  return run.stdout.toString().trim();
};
const bin = '/Applications/Mekk.app/Contents/Helpers/MekkServer.app/Contents/MacOS/MekkServer';

test('a job that runs the starter from before or serves another clone is stale', () => {
  expect(state('/repo/dist/bar.noindex/Mekk.app/Contents/MacOS/Mekk', bin)).toBe('stale');
  expect(state(bin, bin, plist('clone.plist', once, '/repo-old'))).toBe('stale');
});

test('a job that starts Mekk again after Quit is stale', () => {
  expect(state(bin, bin)).toBe('loaded');
  expect(state(bin, bin, plist('before.plist', '<true/>'))).toBe('stale');
  expect(state('', bin)).toBe('missing');
});

test('loading the job waits for the old copy to stop', () => {
  const fake = mkdtempSync(join(dir, 'load-'));
  // launchd still lists the job once after bootout, and refuses the first bootstrap.
  writeFileSync(
    join(fake, 'launchctl'),
    `#!/bin/sh
echo "$@" >> "${fake}/calls"
n=$(grep -c "^$1" "${fake}/calls")
case $1 in print) [ $n = 1 ] ;; bootstrap) [ $n = 2 ] ;; esac
`,
  );
  chmodSync(join(fake, 'launchctl'), 0o755);
  writeFileSync(join(fake, 'sleep'), '#!/bin/sh\n');
  chmodSync(join(fake, 'sleep'), 0o755);
  const run = Bun.spawnSync(['sh', '-c', `. "${script}"; bar_job_load gui/501/job /x/job.plist`], {
    env: { ...process.env, PATH: `${fake}:${process.env.PATH}` },
  });
  expect(run.exitCode).toBe(0);
  expect(readFileSync(join(fake, 'calls'), 'utf8').trim().split('\n')).toEqual([
    'bootout gui/501/job',
    'print gui/501/job',
    'print gui/501/job',
    'bootstrap gui/501 /x/job.plist',
    'bootstrap gui/501 /x/job.plist',
  ]);
});

test('the old starter goes only when the server answers, else its job runs again', () => {
  const move = (answers: boolean) => {
    const at = mkdtempSync(join(dir, 'move-'));
    const [job, before, old] = ['job.plist', 'job.before', 'old'].map((name) => join(at, name));
    writeFileSync(job, 'new');
    writeFileSync(before, 'before');
    mkdirSync(old);
    const fakes = `bar_job_load() { cat "$2" >> "${at}/loaded"; }; bar_answers() { ${answers}; }`;
    const run = Bun.spawnSync(['sh', '-c', `. "${script}"; ${fakes}; bar_job_move job "$@"`, 'sh', job, before, old]);
    return [run.exitCode, readFileSync(join(at, 'loaded'), 'utf8'), readFileSync(job, 'utf8'), existsSync(old)];
  };
  expect(move(true)).toEqual([0, 'new', 'new', false]);
  expect(move(false)).toEqual([1, 'newbefore', 'before', true]);
});
