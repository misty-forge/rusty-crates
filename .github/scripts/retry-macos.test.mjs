import assert from 'node:assert/strict';
import test from 'node:test';
import { retry } from './retry-macos.mjs';

function fixture() {
  const run = {
    id: 42, path: '.github/workflows/ci.yml', run_attempt: 1,
    event: 'pull_request', pull_requests: [{ number: 7 }],
    head_branch: 'feature', head_repository: { id: 1 }, head_sha: 'abc',
    status: 'completed', conclusion: 'failure',
  };
  const job = {
    name: 'platform (macos-latest)', labels: ['macos-latest'],
    conclusion: 'cancelled', runner_id: 0, steps: [],
  };
  const annotations = [
    { path: '.github', annotation_level: 'failure',
      message: 'The job was not acquired by Runner of type hosted even after multiple attempts' },
    { annotation_level: 'notice', message: 'Capacity constraints' },
  ];
  const posts = [];
  const waits = [];
  const pr = { state: 'open', head: { sha: 'abc' } };
  const runs = [run];
  const others = [{ conclusion: 'success' }, { conclusion: 'skipped' }];
  let pending = false;
  function api(path, method) {
    const attempt = run.run_attempt;
    if (method === 'POST') {
      posts.push(path);
      pending = true;
      return;
    }
    if (path === 'actions/runs/42') {
      const result = structuredClone(run);
      if (pending) {
        pending = false;
        run.run_attempt++;
        run.status = 'queued';
      } else run.status = 'completed';
      return result;
    }
    if (path === `actions/runs/42/attempts/${attempt}/jobs?per_page=100`) {
      return { jobs: [...others, { ...job, id: attempt + 10, run_attempt: attempt }],
        total_count: others.length + 1 };
    }
    if (path === `check-runs/${attempt + 10}/annotations?per_page=100`) return annotations;
    if (path === 'pulls/7') return pr;
    if (path === 'branches/main') return { commit: pr.head };
    if (path.startsWith('actions/workflows/ci.yml/runs?')) return { workflow_runs: runs };
    assert.fail(path);
  }
  const execute = (change = () => {}) => retry(structuredClone(run), api, ms => {
    waits.push(ms);
    change(run);
  });
  return { execute, posts, waits, run, job, annotations, others, pr, runs };
}

test('one completion drives three distinct job retries and reports exhaustion', async () => {
  const { execute, posts, waits } = fixture();
  await assert.rejects(execute(), /after three retries/);
  assert.deepEqual(posts, [11, 12, 13].map(id => `actions/jobs/${id}/rerun`));
  assert.deepEqual(waits, [60000, 30000, 30000, 120000, 30000, 30000, 240000, 30000, 30000]);
});

for (const [reason, mutate] of Object.entries({
  cancellation: f => f.run.conclusion = 'cancelled',
  duplicate: f => f.run.run_attempt++,
  spoof: f => f.run.path = 'other.yml',
  windows: f => f.job.labels = ['windows-latest'],
  tests: f => f.job.conclusion = 'failure',
  started: f => f.job.steps.push({}),
  assigned: f => f.job.runner_id++,
  capacity: f => f.annotations.shift(),
  unrelated: f => f.annotations.push({ annotation_level: 'failure' }),
  sibling: f => f.others.push({ conclusion: 'failure' }),
  closed: f => f.pr.state = 'closed',
  stale: f => f.pr.head.sha = 'def',
  superseded: f => f.runs.unshift({ ...f.run, id: 43 }),
})) {
  test(`skip ${reason}`, async () => {
    const f = fixture();
    mutate(f);
    await f.execute();
    assert.deepEqual(f.posts, []);
  });
}

test('manual rerun during backoff wins', async () => {
  const f = fixture();
  await f.execute(run => run.run_attempt++);
  assert.deepEqual(f.posts, []);
});

test('stop on recovery', async () => {
  const f = fixture();
  Object.assign(f.run, { event: 'push', head_branch: 'main' });
  await f.execute(run => {
    if (f.posts.length) run.conclusion = 'success';
  });
  assert.deepEqual(f.posts, ['actions/jobs/11/rerun']);
});
