import http from 'k6/http';
import { check } from 'k6';
import { Counter, Trend } from 'k6/metrics';
import exec from 'k6/execution';

const BASE_URL = (__ENV.BASE_URL || 'http://127.0.0.1:8081').replace(/\/+$/, '');
const SID_TOKEN = (__ENV.SID_TOKEN || '').trim();
const VUS = Number(__ENV.VUS || 1);
const DURATION_SECONDS = Number(__ENV.DURATION_SECONDS || 20);
const STAGE_CSV = __ENV.STAGE_CSV || '';
const SUMMARY_JSON = __ENV.SUMMARY_JSON || '';

if (!SID_TOKEN) {
  throw new Error('SID_TOKEN is required (one valid sid_token cookie shared by all VUs).');
}
if (!Number.isSafeInteger(VUS) || VUS < 1) {
  throw new Error(`VUS must be a positive integer; received '${__ENV.VUS}'.`);
}
if (!Number.isSafeInteger(DURATION_SECONDS) || DURATION_SECONDS < 1) {
  throw new Error(`DURATION_SECONDS must be a positive integer; received '${__ENV.DURATION_SECONDS}'.`);
}

const latency = new Trend('db_access_latency_ms', true);
const failedRequests = new Counter('db_access_failed_requests');
const status200 = new Counter('db_status_200');
const status401 = new Counter('db_status_401');
const status403 = new Counter('db_status_403');
const status429 = new Counter('db_status_429');
const status5xx = new Counter('db_status_5xx');

export const options = {
  vus: VUS,
  duration: `${DURATION_SECONDS}s`,
  gracefulStop: '5s',
  discardResponseBodies: true,
  summaryTrendStats: ['avg', 'min', 'med', 'max', 'p(90)', 'p(95)', 'p(99)'],
};

export default function () {
  const response = http.get(
    `${BASE_URL}/getPatientList?query=${encodeURIComponent('table=patients')}`,
    {
      cookies: { sid_token: SID_TOKEN },
      headers: { Accept: 'application/json' },
      tags: { endpoint: 'getPatientList' },
    },
  );

  latency.add(response.timings.duration);
  if (response.status === 200) status200.add(1);
  else {
    failedRequests.add(1);
    if (response.status === 401) status401.add(1);
    else if (response.status === 403) status403.add(1);
    else if (response.status === 429) status429.add(1);
    else if (response.status >= 500) status5xx.add(1);
  }

  check(response, { 'getPatientList returned HTTP 200': (r) => r.status === 200 });

  if (response.status === 401) {
    exec.test.abort('HTTP 401: SID_TOKEN is invalid or expired; stopping instead of measuring an authentication-failure loop.');
  }
}

function numeric(value) {
  return Number.isFinite(value) ? value : 0;
}

function csvNumber(value) {
  return numeric(value).toFixed(3);
}

export function handleSummary(data) {
  const values = data.metrics.db_access_latency_ms?.values || {};
  const requests = numeric(data.metrics.http_reqs?.values?.count);
  const failed = numeric(data.metrics.db_access_failed_requests?.values?.count);
  const httpFailedRate = numeric(data.metrics.http_req_failed?.values?.rate) * 100;
  const summary = {
    vus: VUS,
    duration_seconds: DURATION_SECONDS,
    requests,
    requests_per_second: numeric(data.metrics.http_reqs?.values?.rate),
    avg_ms: numeric(values.avg),
    p50_ms: numeric(values.med ?? values['p(50)']),
    p95_ms: numeric(values['p(95)']),
    p99_ms: numeric(values['p(99)']),
    max_ms: numeric(values.max),
    failed_requests: failed,
    failed_pct: requests > 0 ? (failed / requests) * 100 : 0,
    http_failed_pct: httpFailedRate,
    status_200: numeric(data.metrics.db_status_200?.values?.count),
    status_401: numeric(data.metrics.db_status_401?.values?.count),
    status_403: numeric(data.metrics.db_status_403?.values?.count),
    status_429: numeric(data.metrics.db_status_429?.values?.count),
    status_5xx: numeric(data.metrics.db_status_5xx?.values?.count),
  };

  const header = 'vus,duration_seconds,requests,requests_per_second,avg_ms,p50_ms,p95_ms,p99_ms,max_ms,failed_requests,failed_pct,http_failed_pct,status_200,status_401,status_403,status_429,status_5xx';
  const row = [
    summary.vus,
    summary.duration_seconds,
    summary.requests,
    csvNumber(summary.requests_per_second),
    csvNumber(summary.avg_ms),
    csvNumber(summary.p50_ms),
    csvNumber(summary.p95_ms),
    csvNumber(summary.p99_ms),
    csvNumber(summary.max_ms),
    summary.failed_requests,
    csvNumber(summary.failed_pct),
    csvNumber(summary.http_failed_pct),
    summary.status_200,
    summary.status_401,
    summary.status_403,
    summary.status_429,
    summary.status_5xx,
  ].join(',');

  const output = {
    stdout: [
      `DB latency | VUs=${summary.vus} | requests=${summary.requests} | RPS=${csvNumber(summary.requests_per_second)}`,
      `latency ms: avg=${csvNumber(summary.avg_ms)} p50=${csvNumber(summary.p50_ms)} p95=${csvNumber(summary.p95_ms)} p99=${csvNumber(summary.p99_ms)} max=${csvNumber(summary.max_ms)}`,
      `failed=${summary.failed_requests} (${csvNumber(summary.failed_pct)}%) | HTTP 401=${summary.status_401} 403=${summary.status_403} 429=${summary.status_429} 5xx=${summary.status_5xx}`,
      '',
    ].join('\n'),
  };
  if (STAGE_CSV) output[STAGE_CSV] = `${header}\n${row}\n`;
  if (SUMMARY_JSON) output[SUMMARY_JSON] = `${JSON.stringify(summary, null, 2)}\n`;
  return output;
}
