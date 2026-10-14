import http from 'k6/http';
import { check, sleep } from 'k6';
import { Counter, Trend } from 'k6/metrics';

const BASE_URL = (__ENV.BASE_URL || 'http://127.0.0.1:8081').replace(/\/+$/, '');
const VUS = Number(__ENV.VUS || 100);
const HOLD_SECONDS = Number(__ENV.HOLD_SECONDS || 60);
const RAMP_SECONDS = Number(__ENV.RAMP_SECONDS || 15);
const SLEEP_SECONDS = Number(__ENV.SLEEP_SECONDS || 0.01);
const P95_THRESHOLD_MS = Number(__ENV.P95_THRESHOLD_MS || 0);

const endpointDuration = new Trend('getpatient_duration', true);
const status200 = new Counter('status_200');
const status401 = new Counter('status_401');
const status403 = new Counter('status_403');
const status429 = new Counter('status_429');
const status500 = new Counter('status_500');
const status503 = new Counter('status_503');
const otherStatus = new Counter('other_status');

const sessionTokens = (__ENV.SID_TOKENS || __ENV.SID_TOKEN || '')
  .split(',')
  .map((value) => value.trim())
  .filter(Boolean);

if (sessionTokens.length === 0) {
  throw new Error('Missing SID_TOKEN/SID_TOKENS.');
}

const options = {
  scenarios: {
    load: {
      executor: 'ramping-vus',
      startVUs: 0,
      stages: [
        { duration: `${RAMP_SECONDS}s`, target: VUS },
        { duration: `${HOLD_SECONDS}s`, target: VUS },
        { duration: `${RAMP_SECONDS}s`, target: 0 },
      ],
      gracefulRampDown: '10s',
    },
  },
  // Capacity runs must continue through overload so each VU stage is recorded.
  // Set P95_THRESHOLD_MS explicitly only when a hard acceptance threshold is desired.
  thresholds: P95_THRESHOLD_MS > 0
    ? { getpatient_duration: [`p(95)<${P95_THRESHOLD_MS}`] }
    : {},
  summaryTrendStats: ['avg', 'min', 'med', 'max', 'p(90)', 'p(95)', 'p(99)'],
};
export { options };

function sessionToken() {
  return sessionTokens[Math.max(0, (__VU - 1) % sessionTokens.length)];
}

export default function () {
  const response = http.get(
    `${BASE_URL}/getPatientList?query=${encodeURIComponent('table=patients')}`,
    {
      headers: { Accept: 'application/json' },
      cookies: { sid_token: sessionToken() },
      tags: { endpoint: 'getPatientList' },
    },
  );

  endpointDuration.add(response.timings.duration, { endpoint: 'getPatientList' });

  switch (response.status) {
    case 200: status200.add(1); break;
    case 401: status401.add(1); break;
    case 403: status403.add(1); break;
    case 429: status429.add(1); break;
    case 500: status500.add(1); break;
    case 503: status503.add(1); break;
    default: otherStatus.add(1); break;
  }

  check(response, {
    'getPatientList status 200': (r) => r.status === 200,
  });

  if (SLEEP_SECONDS > 0) sleep(SLEEP_SECONDS);
}
