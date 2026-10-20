import http from 'k6/http';
import { check, sleep } from 'k6';
import { Counter, Trend } from 'k6/metrics';
import exec from 'k6/execution';
import { loadSessionTokens, preflightSessionTokens } from './session-pool.js';

const BASE_URL = (__ENV.BASE_URL || 'http://127.0.0.1:8081').replace(/\/+$/, '');
const VUS = Number(__ENV.VUS || 100);
const HOLD_SECONDS = Number(__ENV.HOLD_SECONDS || 60);
const RAMP_SECONDS = Number(__ENV.RAMP_SECONDS || 15);
const SLEEP_SECONDS = Number(__ENV.SLEEP_SECONDS || 0.01);
const P95_THRESHOLD_MS = Number(__ENV.P95_THRESHOLD_MS || 0);
const AUTH_MODE = (__ENV.AUTH_MODE || 'session').trim().toLowerCase();
if (!['session', 'backend-capacity'].includes(AUTH_MODE)) {
  throw new Error(`Unsupported AUTH_MODE '${AUTH_MODE}'. Use 'session' or 'backend-capacity'.`);
}

const endpointDuration = new Trend('getpatient_duration', true);
const status200 = new Counter('status_200');
const status401 = new Counter('status_401');
const status403 = new Counter('status_403');
const status429 = new Counter('status_429');
const status500 = new Counter('status_500');
const status503 = new Counter('status_503');
const otherStatus = new Counter('other_status');
const targetRequests = new Counter('target_requests');

const sessionTokens = AUTH_MODE === 'backend-capacity'
  ? []
  : loadSessionTokens({
    listEnv: 'SID_TOKENS',
    singleEnv: 'SID_TOKEN',
    fileEnv: 'SID_TOKENS_FILE',
    requiredCount: VUS,
    allowShared: false,
  });

const options = {
  setupTimeout: '10m',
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

export function setup() {
  if (AUTH_MODE === 'backend-capacity') {
    console.log('AUTH_MODE=backend-capacity: no session cookie or Keycloak preflight; backend must be built with --features backend-capacity-test, started with EZF_BACKEND_CAPACITY_TEST=1, and reached over loopback.');
    return;
  }
  if (__ENV.SESSION_PREFLIGHT_DONE !== '1') {
    preflightSessionTokens(BASE_URL, sessionTokens, VUS, 'getPatientList load test');
  }
}

function sessionToken() {
  // loadSessionTokens verifies a one-to-one VU/session mapping during init.
  return sessionTokens[__VU - 1];
}

export default function () {
  const requestParams = {
    headers: { Accept: 'application/json' },
    tags: { endpoint: 'getPatientList', auth_mode: AUTH_MODE },
  };
  if (AUTH_MODE !== 'backend-capacity') {
    requestParams.cookies = { sid_token: sessionToken() };
  }
  const response = http.get(
    `${BASE_URL}/getPatientList?query=${encodeURIComponent('table=patients')}`,
    requestParams,
  );

  endpointDuration.add(response.timings.duration, { endpoint: 'getPatientList' });
  targetRequests.add(1);

  switch (response.status) {
    case 200: status200.add(1); break;
    case 401:
      status401.add(1);
      exec.test.abort('HTTP 401 from getPatientList; stopping the run to avoid a high-speed authentication-failure loop.');
      return;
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
