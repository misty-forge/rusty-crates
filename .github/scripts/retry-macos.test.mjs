import assert from 'node:assert/strict';
import test from 'node:test';
import { retry, sweep } from './retry-macos.mjs';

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
  const initial = { conclusion: 'failure' };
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
    if (path === 'actions/runs/42/attempts/1') return initial;
    if (path === `actions/runs/42/attempts/${attempt}/jobs?per_page=100`) {
      return { jobs: [...others, { ...job, id: attempt + 10, run_attempt: attempt }],
        total_count: others.length + 1 };
    }
    if (path === `check-runs/${attempt + 10}/annotations?per_page=100`) return annotations;
    if (path === 'pulls/7') return pr;
    if (path === 'branches/main') return { commit: pr.head };
    if (path.startsWith('actions/workflows/ci.yml/runs?')) return { workflow_runs: structuredClone(runs) };
    assert.fail(path);
  }
  const execute = (change = () => {}) => retry(structuredClone(run), api, ms => {
    waits.push(ms);
    change(run);
  });
  return { api, execute, posts, waits, run, job, annotations, others, pr, runs, initial };
}

function approved() {
  const f = fixture();
  f.run.run_attempt = 2;
  f.run.actor = { login: 'github-actions[bot]' };
  f.initial.conclusion = 'action_required';
  return f;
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
  wrongMessage: f => f.annotations[0].message = 'Cancelled manually',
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

test('scheduled run becomes stale during backoff', async () => {
  const f = fixture();
  Object.assign(f.run, { event: 'schedule', head_branch: 'main' });
  await f.execute(() => { f.pr.head.sha = 'def'; });
  assert.deepEqual(f.posts, []);
});

test('PR closes while checking for superseding runs', async () => {
  const f = fixture();
  let waited = false;
  await retry(f.run, (path, method) => {
    if (waited && path.includes('workflows/')) f.pr.state = 'closed';
    return f.api(path, method);
  }, () => { waited = true; });
  assert.equal(f.pr.state, 'closed');
  assert.deepEqual(f.posts, []);
});

test('interrupted polling cannot claim a later failed attempt on replay', async () => {
  const f = fixture();
  const event = structuredClone(f.run);
  let failures = 0;
  const api = (path, method) => {
    if (f.run.run_attempt === 2) {
      failures++;
      throw new Error('offline');
    }
    return f.api(path, method);
  };
  await assert.rejects(retry(event, api, () => {}), /offline/);
  assert.equal(failures, 3);
  f.run.status = 'completed';
  await assert.rejects(retry(event, f.api, () => {}), /manually/);
  assert.deepEqual(f.posts, ['actions/jobs/11/rerun']);
});

test('recheck supersession after a transient PR read failure', async () => {
  const f = fixture();
  let waited = false;
  await retry(f.run, (path, method) => {
    if (waited && path === 'pulls/7' && f.runs.length === 1) throw new Error('timeout');
    return f.api(path, method);
  }, ms => {
    waited = true;
    if (ms === 5000) f.runs.unshift({ ...f.run, id: 43 });
  });
  assert.equal(f.runs.length, 2);
  assert.deepEqual(f.posts, []);
});

test('never repeat ambiguous writes', async () => {
  const f = fixture();
  await assert.rejects(retry(f.run, (path, method) => {
    const result = f.api(path, method);
    if (method === 'POST') throw new Error('timeout');
    return result;
  }, () => {}), /timeout/);
  assert.deepEqual(f.posts, ['actions/jobs/11/rerun']);
});

test('approved run gets three retries from attempt 2', async () => {
  const f = approved();
  await assert.rejects(f.execute(), /after three retries/);
  assert.deepEqual(f.posts, [12, 13, 14].map(id => `actions/jobs/${id}/rerun`));
});

test('manual rerun of an approved run is not taken over', async () => {
  const f = approved();
  f.run.run_attempt = 3;
  await f.execute();
  assert.deepEqual(f.posts, []);
});

test('report a retry that waits for approval', async () => {
  const f = approved();
  await assert.rejects(f.execute(run => {
    if (f.posts.length) run.conclusion = 'action_required';
  }), /waits for approval/);
  assert.deepEqual(f.posts, ['actions/jobs/12/rerun']);
});

test('sweep retries a failure that the trigger missed', async () => {
  const f = approved();
  let query;
  await sweep((path, method) => {
    if (path.includes('workflows/')) query ??= new URLSearchParams(path.split('?')[1]);
    return f.api(path, method);
  }, () => {
    if (f.posts.length) f.run.conclusion = 'success';
  });
  assert.equal(query.get('actor'), 'github-actions[bot]');
  assert.equal(query.get('status'), 'failure');
  assert.deepEqual(f.posts, ['actions/jobs/12/rerun']);
});

test('sweep retries other runs when one fails', async () => {
  const f = approved();
  const broken = { ...f.run, id: 41 };
  await assert.rejects(sweep((path, method) => {
    if (path.includes('actor=')) return { workflow_runs: [broken, structuredClone(f.run)] };
    if (path.startsWith('actions/runs/41')) throw Object.assign(new Error('gone'), { status: 404 });
    return f.api(path, method);
  }, () => {
    if (f.posts.length) f.run.conclusion = 'success';
  }), /gone/);
  assert.deepEqual(f.posts, ['actions/jobs/12/rerun']);
});

test('sweep reports exhaustion once', async () => {
  const f = approved();
  await assert.rejects(sweep(f.api, () => {}), /after three retries/);
  assert.equal(f.posts.length, 3);
  await sweep(f.api, () => {});
  assert.equal(f.posts.length, 3);
});

for (const [reason, mutate] of Object.entries({
  'run of another actor': f => f.run.actor.login = 'pamburus',
  'manual rerun': f => f.initial.conclusion = 'failure',
  'stale commit': f => f.pr.head.sha = 'def',
  'closed PR': f => f.pr.state = 'closed',
})) {
  test(`sweep skips ${reason} without waiting`, async () => {
    const f = approved();
    mutate(f);
    await sweep(f.api, ms => f.waits.push(ms));
    assert.deepEqual(f.posts, []);
    assert.deepEqual(f.waits, []);
  });
}
